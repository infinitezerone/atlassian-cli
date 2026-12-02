use serde_json::{json, Value};

use super::cli::{
    CommentDeletePrArgs, CommentPrArgs, CommentReactPrArgs, CommentUpdatePrArgs, CreatePrArgs,
    DiffPrArgs, GetPrArgs, ListPrsArgs, UpdatePrArgs,
};
use crate::error::AppError;
use crate::http::HttpClient;
use crate::module::WritePolicy;
use crate::utils::{format_bitbucket_mention, parse_bitbucket_pr, parse_bitbucket_repo};

/// Bitbucket 产品客户端
pub struct Bitbucket {
    http: HttpClient,
    policy: WritePolicy,
}

impl Bitbucket {
    pub fn new(http: HttpClient, policy: WritePolicy) -> Self {
        Self { http, policy }
    }

    /// POST /rest/api/1.0/projects/{p}/repos/{r}/pull-requests (支持自动加载网页预设 Reviewer 与手动扩展，支持 --url 仓库链接)
    pub async fn create_pr(&self, a: &CreatePrArgs) -> Result<Value, AppError> {
        let (project, repo) = parse_bitbucket_repo(
            a.url.as_deref(),
            a.project.as_deref(),
            a.repo.as_deref(),
        )?;

        let path = format!(
            "/rest/api/1.0/projects/{}/repos/{}/pull-requests",
            urlencoding::encode(&project),
            urlencoding::encode(&repo)
        );

        let mut reviewer_names: Vec<String> = Vec::new();

        // 1. 自动尝试从网页端的 default-reviewers conditions 获取预设 Reviewer (按源分支与目标分支精确过滤)
        //    dry-run 模式跳过该只读探测,预览中注明"将自动加载网页预设"
        if !a.no_default_reviewers && !self.policy.dry_run {
            let cond_path = format!(
                "/rest/default-reviewers/1.0/projects/{}/repos/{}/conditions",
                urlencoding::encode(&project),
                urlencoding::encode(&repo)
            );
            if let Ok(cond_raw) = self.http.get(&cond_path).await {
                if let Some(arr) = cond_raw.as_array() {
                    for cond in arr {
                        let source_match = matches_ref_matcher(&cond["sourceRefMatcher"], &a.from);
                        let target_match = matches_ref_matcher(&cond["targetRefMatcher"], &a.to);
                        if source_match && target_match {
                            if let Some(revs) = cond["reviewers"].as_array() {
                                for r in revs {
                                    if let Some(uname) = r["name"].as_str() {
                                        if !uname.is_empty() && !reviewer_names.contains(&uname.to_string()) {
                                            reviewer_names.push(uname.to_string());
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        // 2. 追加用户通过 --reviewers 手动传入的评审人
        if let Some(ref rev_str) = a.reviewers {
            for item in rev_str.split(',') {
                let clean = crate::utils::parse_username(item);
                if !clean.is_empty() && !reviewer_names.contains(&clean) {
                    reviewer_names.push(clean);
                }
            }
        }

        let reviewers_payload: Vec<Value> = reviewer_names
            .iter()
            .map(|name| json!({ "user": { "name": name } }))
            .collect();

        let body = json!({
            "title": a.title,
            "description": a.description,
            "fromRef": { "id": format!("refs/heads/{}", a.from) },
            "toRef": { "id": format!("refs/heads/{}", a.to) },
            "reviewers": reviewers_payload,
        });

        let target = format!("{}/{}", project, repo);
        if self.policy.dry_run {
            let hint = if !a.no_default_reviewers {
                Some("只读预览:网页预设 Reviewer 将在实际执行时自动加载。确认执行请追加 --confirm")
            } else {
                None
            };
            return Ok(crate::module::preview_json(
                "bitbucket.create-pr",
                "POST",
                &path,
                &target,
                Some(&body),
                hint,
            ));
        }
        crate::module::require_confirmed(&self.policy)?;

        let raw = self.http.post(&path, body).await?;
        if crate::module::is_replayed(&raw) {
            return Ok(raw);
        }
        let res_reviewers = raw["reviewers"]
            .as_array()
            .map(|arr| {
                arr.iter()
                    .map(|r| {
                        let uname = r["user"]["name"].as_str().unwrap_or("");
                        let dname = r["user"]["displayName"].as_str().unwrap_or("");
                        json!({
                            "username": uname,
                            "displayName": dname,
                            "mention_syntax": format_bitbucket_mention(uname),
                        })
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();

        Ok(json!({
            "status": "success",
            "pr_id": raw["id"],
            "title": raw["title"],
            "state": raw["state"],
            "from": raw["fromRef"]["displayId"],
            "to": raw["toRef"]["displayId"],
            "reviewers_count": res_reviewers.len(),
            "reviewers": res_reviewers,
            "link": raw["links"]["self"][0]["href"],
        }))
    }

    /// PUT /rest/api/1.0/projects/{p}/repos/{r}/pull-requests/{id} (修改 PR 标题、描述或评审人)
    pub async fn update_pr(&self, a: &UpdatePrArgs) -> Result<Value, AppError> {
        let (project, repo, pr_id) = parse_bitbucket_pr(&a.id_or_url, a.project.as_deref(), a.repo.as_deref())?;

        if a.title.is_none() && a.description.is_none() && a.reviewers.is_none() && a.version.is_none() {
            return Err(AppError::param_invalid(
                "未提供任何需要更新的字段 (请至少指定 --title、--description 或 --reviewers)",
            ));
        }

        let path = format!(
            "/rest/api/1.0/projects/{}/repos/{}/pull-requests/{}",
            urlencoding::encode(&project),
            urlencoding::encode(&repo),
            urlencoding::encode(&pr_id)
        );

        // 1. 如果是非 dry-run 或需要自动合并现有字段，查询当前 PR 详情
        let (version, title, description, reviewers_payload) = if self.policy.dry_run {
            let ver = a.version.unwrap_or(0);
            let t = a.title.clone().unwrap_or_else(|| "<保留原有标题>".to_string());
            let d = a.description.clone().unwrap_or_else(|| "<保留原有描述>".to_string());
            let revs: Vec<Value> = if let Some(ref r_str) = a.reviewers {
                r_str
                    .split(',')
                    .map(|s| crate::utils::parse_username(s))
                    .filter(|s| !s.is_empty())
                    .map(|name| json!({ "user": { "name": name } }))
                    .collect()
            } else {
                Vec::new()
            };
            (ver, t, d, revs)
        } else {
            let current = self.http.get(&path).await?;
            let ver = match a.version {
                Some(v) => v,
                None => current["version"]
                    .as_u64()
                    .ok_or_else(|| AppError::http_error("无法获取当前 PR 的 version 版本号"))?,
            };
            let t = a
                .title
                .clone()
                .or_else(|| current["title"].as_str().map(|s| s.to_string()))
                .unwrap_or_default();
            let d = a
                .description
                .clone()
                .or_else(|| current["description"].as_str().map(|s| s.to_string()))
                .unwrap_or_default();

            let revs: Vec<Value> = if let Some(ref r_str) = a.reviewers {
                let mut names: Vec<String> = Vec::new();
                for item in r_str.split(',') {
                    let clean = crate::utils::parse_username(item);
                    if !clean.is_empty() && !names.contains(&clean) {
                        names.push(clean);
                    }
                }
                names
                    .iter()
                    .map(|name| json!({ "user": { "name": name } }))
                    .collect()
            } else if let Some(curr_revs) = current["reviewers"].as_array() {
                curr_revs.clone()
            } else {
                Vec::new()
            };

            (ver, t, d, revs)
        };

        let mut body = json!({
            "version": version,
            "title": title,
            "description": description,
        });
        if !reviewers_payload.is_empty() {
            body["reviewers"] = Value::Array(reviewers_payload);
        }

        let target = format!("{}/{}/PR-{}", project, repo, pr_id);
        if self.policy.dry_run {
            let hint = if a.version.is_none() {
                Some("只读预览:实际执行时将自动查询并合并当前 PR 原有字段与版本号。确认执行请追加 --confirm")
            } else {
                None
            };
            return Ok(crate::module::preview_json(
                "bitbucket.update-pr",
                "PUT",
                &path,
                &target,
                Some(&body),
                hint,
            ));
        }
        crate::module::require_confirmed(&self.policy)?;

        let raw = self.http.put(&path, body).await?;
        if crate::module::is_replayed(&raw) {
            return Ok(raw);
        }

        let res_reviewers = raw["reviewers"]
            .as_array()
            .map(|arr| {
                arr.iter()
                    .map(|r| {
                        let uname = r["user"]["name"].as_str().unwrap_or("");
                        let dname = r["user"]["displayName"].as_str().unwrap_or("");
                        json!({
                            "username": uname,
                            "displayName": dname,
                            "mention_syntax": format_bitbucket_mention(uname),
                        })
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();

        let link = raw["links"]["self"]
            .as_array()
            .and_then(|arr| arr.first())
            .and_then(|obj| obj["href"].as_str())
            .unwrap_or("")
            .to_string();

        Ok(json!({
            "status": "success",
            "pr_id": raw["id"],
            "version": raw["version"],
            "title": raw["title"],
            "description": raw["description"],
            "state": raw["state"],
            "project": project,
            "repo": repo,
            "reviewers_count": res_reviewers.len(),
            "reviewers": res_reviewers,
            "link": link,
        }))
    }

    /// GET /rest/api/1.0/projects/{p}/repos/{r}/pull-requests/{id} (支持直接传入完整 PR 网页 URL)
    pub async fn get_pr(&self, a: &GetPrArgs) -> Result<Value, AppError> {
        let (project, repo, pr_id) = parse_bitbucket_pr(&a.id_or_url, a.project.as_deref(), a.repo.as_deref())?;
        crate::utils::ensure_clean_id("Bitbucket PR id", &pr_id)?;
        let path = format!(
            "/rest/api/1.0/projects/{}/repos/{}/pull-requests/{}",
            urlencoding::encode(&project),
            urlencoding::encode(&repo),
            urlencoding::encode(&pr_id)
        );
        let raw = self.http.get(&path).await?;
        Ok(json!({
            "pr_id": raw["id"],
            "title": raw["title"],
            "state": raw["state"],
            "from": raw["fromRef"]["displayId"],
            "to": raw["toRef"]["displayId"],
            "author": raw["author"]["user"]["displayName"],
            "created": raw["createdDate"],
            "link": raw["links"]["self"][0]["href"],
        }))
    }

    /// GET /rest/api/1.0/projects/{p}/repos/{r}/pull-requests/{id}/changes 与 /diff
    pub async fn get_pr_diff(&self, a: &DiffPrArgs) -> Result<Value, AppError> {
        let (project, repo, pr_id) = parse_bitbucket_pr(&a.id_or_url, a.project.as_deref(), a.repo.as_deref())?;

        let changes_path = format!(
            "/rest/api/1.0/projects/{}/repos/{}/pull-requests/{}/changes",
            urlencoding::encode(&project),
            urlencoding::encode(&repo),
            urlencoding::encode(&pr_id)
        );
        let changes_raw = self
            .http
            .get_with_query(&changes_path, &[("limit", "200")])
            .await?;

        let files: Vec<Value> = changes_raw["values"]
            .as_array()
            .map(|arr| {
                arr.iter()
                    .map(|item| {
                        let path = item["path"]["toString"].as_str().unwrap_or("");
                        let change_type = item["type"].as_str().unwrap_or("");
                        json!({
                            "path": path,
                            "type": change_type,
                            "percent_unchanged": item["percentUnchanged"],
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();

        // 如果用户指定了 --stat，则只返回变动文件清单与总数，0 字节拉取全量 diff (极度节省 Token)
        if a.stat {
            return Ok(json!({
                "pr_id": pr_id,
                "project": project,
                "repo": repo,
                "stat_only": true,
                "changed_files_count": files.len(),
                "files": files,
            }));
        }

        let diff_path = format!(
            "/rest/api/1.0/projects/{}/repos/{}/pull-requests/{}/diff",
            urlencoding::encode(&project),
            urlencoding::encode(&repo),
            urlencoding::encode(&pr_id)
        );
        let diff_raw = self.http.get(&diff_path).await;

        let file_filter = a.file.as_deref().map(str::trim).filter(|s| !s.is_empty());

        let mut total_lines_accum = 0usize;
        let mut lines_collected = 0usize;
        let max_lines = if a.max_lines == 0 { usize::MAX } else { a.max_lines };
        let offset = a.offset;

        let diffs = match diff_raw {
            Ok(raw) => raw["diffs"]
                .as_array()
                .map(|arr| {
                    arr.iter()
                        .filter_map(|d| {
                            let src = d["source"]["toString"].as_str();
                            let dst = d["destination"]["toString"].as_str();
                            let file_name = dst.or(src).unwrap_or("");

                            // 文件名过滤 (精确匹配或后缀路径匹配)
                            if let Some(target) = file_filter {
                                if file_name != target && !file_name.ends_with(&format!("/{}", target)) {
                                    return None;
                                }
                            }

                            let hunks = d["hunks"]
                                .as_array()
                                .map(|harr| {
                                    harr.iter()
                                        .filter_map(|h| {
                                            let segments = h["segments"]
                                                .as_array()
                                                .map(|sarr| {
                                                    sarr.iter()
                                                        .filter_map(|seg| {
                                                            let stype = seg["type"].as_str().unwrap_or("");
                                                            let lines: Vec<String> = seg["lines"]
                                                                .as_array()
                                                                .map(|larr| {
                                                                    larr.iter()
                                                                        .filter_map(|l| {
                                                                            l["line"].as_str().map(|s| s.to_string())
                                                                        })
                                                                        .collect()
                                                                })
                                                                .unwrap_or_default();

                                                            let segment_line_count = lines.len();
                                                            total_lines_accum += segment_line_count;

                                                            // 截断与分页控制
                                                            if total_lines_accum <= offset {
                                                                return None;
                                                            }
                                                            if lines_collected >= max_lines {
                                                                return None;
                                                            }

                                                            let lines_to_take = (max_lines - lines_collected).min(segment_line_count);
                                                            lines_collected += lines_to_take;

                                                            Some(json!({
                                                                "type": stype,
                                                                "lines_count": segment_line_count,
                                                                "snippet": lines.iter().take(lines_to_take).cloned().collect::<Vec<_>>(),
                                                            }))
                                                        })
                                                        .collect::<Vec<_>>()
                                                })
                                                .unwrap_or_default();

                                            if segments.is_empty() {
                                                None
                                            } else {
                                                Some(json!({
                                                    "source_line": h["sourceLine"],
                                                    "destination_line": h["destinationLine"],
                                                    "segments": segments,
                                                }))
                                            }
                                        })
                                        .collect::<Vec<_>>()
                                })
                                .unwrap_or_default();

                            Some(json!({
                                "file": file_name,
                                "hunks": hunks,
                            }))
                        })
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default(),
            Err(_) => Vec::new(),
        };

        let truncated = total_lines_accum > offset + lines_collected;

        Ok(json!({
            "pr_id": pr_id,
            "project": project,
            "repo": repo,
            "file_filter": file_filter.unwrap_or(""),
            "changed_files_count": files.len(),
            "files": files,
            "total_lines": total_lines_accum,
            "lines_returned": lines_collected,
            "truncated": truncated,
            "diffs": diffs,
        }))
    }

    /// GET /rest/api/1.0/projects/{p}/repos/{r}/pull-requests/{id}/activities
    /// 并对每条顶层评论并发拉取 /comments/{cid} 以展开完整嵌套回复树
    pub async fn get_pr_comments(&self, a: &GetPrArgs) -> Result<Value, AppError> {
        let (project, repo, pr_id) = parse_bitbucket_pr(&a.id_or_url, a.project.as_deref(), a.repo.as_deref())?;
        let activities_path = format!(
            "/rest/api/1.0/projects/{}/repos/{}/pull-requests/{}/activities",
            urlencoding::encode(&project),
            urlencoding::encode(&repo),
            urlencoding::encode(&pr_id)
        );

        let mut comment_activities: Vec<Value> = Vec::new();
        let mut start: usize = 0;
        for _ in 0..10 {
            let start_str = start.to_string();
            let raw = self
                .http
                .get_with_query(&activities_path, &[("limit", "100"), ("start", &start_str)])
                .await?;

            if let Some(arr) = raw["values"].as_array() {
                for act in arr {
                    if act["action"].as_str() == Some("COMMENTED") {
                        comment_activities.push(act.clone());
                    }
                }
            }

            if raw["isLastPage"].as_bool().unwrap_or(true) {
                break;
            }
            match raw["nextPageStart"].as_u64() {
                Some(next) if (next as usize) > start => start = next as usize,
                _ => break,
            }
        }

        // 并发逐条拉取 /comments/{cid} 获取完整子回复树 (activities 接口不返回子回复)
        let semaphore = std::sync::Arc::new(tokio::sync::Semaphore::new(8));
        let mut join_set = tokio::task::JoinSet::new();

        for (idx, act) in comment_activities.iter().enumerate() {
            if let Some(cid) = act["comment"]["id"].as_u64() {
                let http = self.http.clone();
                let sem = semaphore.clone();
                let detail_path = format!(
                    "/rest/api/1.0/projects/{}/repos/{}/pull-requests/{}/comments/{}",
                    urlencoding::encode(&project),
                    urlencoding::encode(&repo),
                    urlencoding::encode(&pr_id),
                    cid
                );
                join_set.spawn(async move {
                    let _permit = sem.acquire().await;
                    let res = http.get(&detail_path).await;
                    (idx, res)
                });
            }
        }

        let mut fetched_details: Vec<Option<Value>> = vec![None; comment_activities.len()];
        while let Some(joined) = join_set.join_next().await {
            if let Ok((idx, Ok(detail))) = joined {
                fetched_details[idx] = Some(detail);
            }
        }

        let mut total_comments_count = 0usize;
        let comments: Vec<Value> = comment_activities
            .iter()
            .enumerate()
            .map(|(idx, act)| {
                let root = fetched_details[idx].as_ref().unwrap_or(&act["comment"]);
                let (node, count) = format_comment_tree(root, Some(&act["commentAnchor"]));
                total_comments_count += count;
                node
            })
            .collect();

        Ok(json!({
            "pr_id": pr_id,
            "project": project,
            "repo": repo,
            "comments_count": comments.len(),
            "total_comments_count": total_comments_count,
            "comments": comments,
        }))
    }

    /// POST /rest/api/1.0/projects/{p}/repos/{r}/pull-requests/{id}/comments (支持全局评论与指定文件/行号的行内评论)
    pub async fn add_pr_comment(&self, a: &CommentPrArgs) -> Result<Value, AppError> {
        let (project, repo, pr_id) = parse_bitbucket_pr(&a.id_or_url, a.project.as_deref(), a.repo.as_deref())?;
        let path = format!(
            "/rest/api/1.0/projects/{}/repos/{}/pull-requests/{}/comments",
            urlencoding::encode(&project),
            urlencoding::encode(&repo),
            urlencoding::encode(&pr_id)
        );

        let comment_text = a.get_text()?;
        let mut body = json!({ "text": comment_text });

        if let Some(parent_id) = a.parent {
            body["parent"] = json!({ "id": parent_id });
        }

        if let Some(ref file_path) = a.file {
            let mut anchor = serde_json::Map::new();
            anchor.insert("path".to_string(), json!(file_path));
            if let Some(line_num) = a.line {
                anchor.insert("line".to_string(), json!(line_num));
                anchor.insert("lineType".to_string(), json!(a.line_type.to_uppercase()));
                anchor.insert("fileType".to_string(), json!(a.file_type.to_uppercase()));
            }
            body["anchor"] = Value::Object(anchor);
        }

        if self.policy.dry_run {
            return Ok(crate::module::preview_json("bitbucket.comment-pr", "POST", &path, &pr_id, Some(&body), None));
        }
        crate::module::require_confirmed(&self.policy)?;

        let raw = self.http.post(&path, body).await?;
        if crate::module::is_replayed(&raw) {
            return Ok(raw);
        }

        let anchor_info = if !raw["commentAnchor"].is_null() {
            json!({
                "file_path": raw["commentAnchor"]["path"],
                "line": raw["commentAnchor"]["line"],
                "line_type": raw["commentAnchor"]["lineType"],
                "file_type": raw["commentAnchor"]["fileType"],
            })
        } else {
            Value::Null
        };

        Ok(json!({
            "status": "success",
            "comment_id": raw["id"],
            "version": raw["version"],
            "pr_id": pr_id,
            "project": project,
            "repo": repo,
            "author": raw["author"]["displayName"],
            "text": raw["text"],
            "anchor": anchor_info,
        }))
    }

    /// 辅助方法: 获取单条评论的当前最新 version 版本号 (用于乐观锁)
    pub async fn get_pr_comment_version(
        &self,
        project: &str,
        repo: &str,
        pr_id: &str,
        comment_id: u64,
    ) -> Result<u64, AppError> {
        let path = format!(
            "/rest/api/1.0/projects/{}/repos/{}/pull-requests/{}/comments/{}",
            urlencoding::encode(project),
            urlencoding::encode(repo),
            urlencoding::encode(pr_id),
            comment_id
        );
        let raw = self.http.get(&path).await?;
        raw["version"]
            .as_u64()
            .ok_or_else(|| AppError::http_error("无法从 Bitbucket 获取评论版本号 (version 缺失)"))
    }

    /// PUT /rest/api/1.0/projects/{p}/repos/{r}/pull-requests/{id}/comments/{commentId}
    pub async fn update_pr_comment(&self, a: &CommentUpdatePrArgs) -> Result<Value, AppError> {
        let (project, repo, pr_id) = parse_bitbucket_pr(&a.id_or_url, a.project.as_deref(), a.repo.as_deref())?;
        let comment_text = a.get_text()?;

        let version = match a.version {
            Some(v) => v,
            None => {
                if self.policy.dry_run {
                    0
                } else {
                    self.get_pr_comment_version(&project, &repo, &pr_id, a.comment_id).await?
                }
            }
        };

        let path = format!(
            "/rest/api/1.0/projects/{}/repos/{}/pull-requests/{}/comments/{}",
            urlencoding::encode(&project),
            urlencoding::encode(&repo),
            urlencoding::encode(&pr_id),
            a.comment_id
        );

        let body = json!({
            "version": version,
            "text": comment_text,
        });

        let target = format!("{}/{}/PR-{}/comment-{}", project, repo, pr_id, a.comment_id);
        if self.policy.dry_run {
            let hint = if a.version.is_none() {
                Some("只读预览:实际执行时将自动查询最新评论版本号 (version)。确认执行请追加 --confirm")
            } else {
                None
            };
            return Ok(crate::module::preview_json("bitbucket.comment-update", "PUT", &path, &target, Some(&body), hint));
        }
        crate::module::require_confirmed(&self.policy)?;

        let raw = self.http.put(&path, body).await?;
        if crate::module::is_replayed(&raw) {
            return Ok(raw);
        }

        Ok(json!({
            "status": "success",
            "comment_id": raw["id"],
            "version": raw["version"],
            "pr_id": pr_id,
            "project": project,
            "repo": repo,
            "author": raw["author"]["displayName"],
            "text": raw["text"],
        }))
    }

    /// DELETE /rest/api/1.0/projects/{p}/repos/{r}/pull-requests/{id}/comments/{commentId}?version={version}
    pub async fn delete_pr_comment(&self, a: &CommentDeletePrArgs) -> Result<Value, AppError> {
        let (project, repo, pr_id) = parse_bitbucket_pr(&a.id_or_url, a.project.as_deref(), a.repo.as_deref())?;

        let version = match a.version {
            Some(v) => v,
            None => {
                if self.policy.dry_run {
                    0
                } else {
                    self.get_pr_comment_version(&project, &repo, &pr_id, a.comment_id).await?
                }
            }
        };

        let path = format!(
            "/rest/api/1.0/projects/{}/repos/{}/pull-requests/{}/comments/{}?version={}",
            urlencoding::encode(&project),
            urlencoding::encode(&repo),
            urlencoding::encode(&pr_id),
            a.comment_id,
            version
        );

        let target = format!("{}/{}/PR-{}/comment-{}", project, repo, pr_id, a.comment_id);
        if self.policy.dry_run {
            let hint = if a.version.is_none() {
                Some("只读预览:实际执行时将自动查询最新评论版本号 (version)。确认执行请追加 --confirm")
            } else {
                None
            };
            return Ok(crate::module::preview_json("bitbucket.comment-delete", "DELETE", &path, &target, None, hint));
        }
        crate::module::require_confirmed(&self.policy)?;

        let raw = self.http.delete(&path).await?;
        if crate::module::is_replayed(&raw) {
            return Ok(raw);
        }

        Ok(json!({
            "status": "success",
            "comment_id": a.comment_id,
            "pr_id": pr_id,
            "project": project,
            "repo": repo,
            "message": format!("PR #{} 评论 #{} 已成功删除", pr_id, a.comment_id),
        }))
    }

    /// PUT/DELETE /rest/comment-likes/latest/projects/{p}/repos/{r}/pull-requests/{id}/comments/{commentId}/reactions/{emoticon}
    pub async fn react_pr_comment(&self, a: &CommentReactPrArgs) -> Result<Value, AppError> {
        let (project, repo, pr_id) =
            parse_bitbucket_pr(&a.id_or_url, a.project.as_deref(), a.repo.as_deref())?;
        let emoticon = a.get_emoticon();
        crate::utils::ensure_clean_id("emoticon", &emoticon)?;

        let path = format!(
            "/rest/comment-likes/latest/projects/{}/repos/{}/pull-requests/{}/comments/{}/reactions/{}",
            urlencoding::encode(&project),
            urlencoding::encode(&repo),
            urlencoding::encode(&pr_id),
            a.comment_id,
            urlencoding::encode(&emoticon)
        );

        let method = if a.remove { "DELETE" } else { "PUT" };
        let target = format!(
            "{}/{}/PR-{}/comment-{}/{}",
            project, repo, pr_id, a.comment_id, emoticon
        );

        if self.policy.dry_run {
            return Ok(crate::module::preview_json(
                "bitbucket.comment-react",
                method,
                &path,
                &target,
                None,
                None,
            ));
        }
        crate::module::require_confirmed(&self.policy)?;

        let raw = if a.remove {
            self.http.delete(&path).await?
        } else {
            self.http.put_empty(&path).await?
        };

        if crate::module::is_replayed(&raw) {
            return Ok(raw);
        }

        Ok(json!({
            "status": "success",
            "action": if a.remove { "removed" } else { "added" },
            "emoticon": emoticon,
            "comment_id": a.comment_id,
            "pr_id": pr_id,
            "project": project,
            "repo": repo,
        }))
    }

    /// GET /rest/api/1.0/users?filter={query}&limit={limit}
    pub async fn search_users(&self, query: &str, limit: u32) -> Result<Value, AppError> {
        let limit_str = limit.to_string();
        let raw = self
            .http
            .get_with_query(
                "/rest/api/1.0/users",
                &[("filter", query), ("limit", &limit_str)],
            )
            .await?;

        let q_lower = query.trim().to_lowercase();

        let users = raw["values"].as_array().map(|arr| {
            arr.iter().map(|u| {
                let username = u["name"].as_str().unwrap_or("");
                let display_name = u["displayName"].as_str().unwrap_or("");
                let email = u["emailAddress"].as_str().unwrap_or("");
                let active = u["active"].as_bool().unwrap_or(true);

                let exact_match = username.to_lowercase() == q_lower
                    || display_name.to_lowercase() == q_lower
                    || email.to_lowercase() == q_lower;

                json!({
                    "username": username,
                    "displayName": display_name,
                    "email": email,
                    "active": active,
                    "exact_match": exact_match,
                    "mention_syntax": format_bitbucket_mention(username),
                })
            }).collect::<Vec<_>>()
        }).unwrap_or_default();

        let has_exact = users.iter().any(|u| u["exact_match"] == true);
        let is_ambiguous = users.len() > 1 && !has_exact;

        Ok(json!({
            "query": query,
            "count": users.len(),
            "has_exact_match": has_exact,
            "is_ambiguous": is_ambiguous,
            "users": users,
        }))
    }

    /// 查询 Pull Requests (支持未指定仓库时的全局个人仪表盘模式与指定仓库时的单仓库模式)
    ///
    /// - 全局仪表盘模式: GET /rest/api/1.0/dashboard/pull-requests?state={state}&role={role}&limit={limit}
    /// - 单仓库模式: GET /rest/api/1.0/projects/{p}/repos/{r}/pull-requests?state={state}&limit={limit}
    pub async fn list_prs(&self, a: &ListPrsArgs) -> Result<Value, AppError> {
        let state_upper = a.state.to_uppercase();
        let limit_str = a.limit.to_string();

        let has_repo_target = a.url.is_some() || (a.project.is_some() && a.repo.is_some());
        let has_partial_repo = (a.project.is_some() && a.repo.is_none()) || (a.project.is_none() && a.repo.is_some());

        if has_partial_repo && a.url.is_none() {
            return Err(AppError::param_invalid(
                "若要按指定仓库过滤 PR，必须同时提供 --project 和 --repo（或传入 --url 仓库链接）；若要查全局个人 PR，请不要传任何仓库参数",
            ));
        }

        if has_repo_target {
            let (project, repo) = parse_bitbucket_repo(
                a.url.as_deref(),
                a.project.as_deref(),
                a.repo.as_deref(),
            )?;

            let path = format!(
                "/rest/api/1.0/projects/{}/repos/{}/pull-requests",
                urlencoding::encode(&project),
                urlencoding::encode(&repo)
            );

            let raw = self
                .http
                .get_with_query(
                    &path,
                    &[("state", &state_upper), ("limit", &limit_str)],
                )
                .await?;

            let prs = extract_prs_list(&raw, self.http.base_url(), Some((&project, &repo)));

            Ok(json!({
                "mode": "repository",
                "project": project,
                "repo": repo,
                "state": state_upper,
                "count": prs.len(),
                "pull_requests": prs,
            }))
        } else {
            let role_upper = a.role.to_uppercase();
            let path = "/rest/api/1.0/dashboard/pull-requests";

            let raw = self
                .http
                .get_with_query(
                    path,
                    &[("state", &state_upper), ("role", &role_upper), ("limit", &limit_str)],
                )
                .await?;

            let prs = extract_prs_list(&raw, self.http.base_url(), None);

            Ok(json!({
                "mode": "dashboard",
                "role": role_upper,
                "state": state_upper,
                "count": prs.len(),
                "pull_requests": prs,
            }))
        }
    }

    /// POST /rest/api/1.0/projects/{p}/repos/{r}/pull-requests/{id}/approve (支持直接传入网页 URL)
    pub async fn approve_pr(&self, a: &GetPrArgs) -> Result<Value, AppError> {
        let (project, repo, pr_id) = parse_bitbucket_pr(&a.id_or_url, a.project.as_deref(), a.repo.as_deref())?;
        let path = format!(
            "/rest/api/1.0/projects/{}/repos/{}/pull-requests/{}/approve",
            urlencoding::encode(&project),
            urlencoding::encode(&repo),
            urlencoding::encode(&pr_id)
        );
        if self.policy.dry_run {
            return Ok(crate::module::preview_json(
                "bitbucket.approve-pr",
                "POST",
                &path,
                &pr_id,
                Some(&json!({})),
                None,
            ));
        }
        crate::module::require_confirmed(&self.policy)?;
        let raw = self.http.post(&path, json!({})).await?;
        if crate::module::is_replayed(&raw) {
            return Ok(raw);
        }

        Ok(json!({
            "status": "success",
            "pr_id": pr_id,
            "project": project,
            "repo": repo,
            "approved": true,
            "user": raw["user"]["displayName"].as_str().unwrap_or(""),
            "approved_status": raw["status"].as_str().unwrap_or("APPROVED"),
        }))
    }
}

/// 递归展开 Bitbucket PR 评论及其嵌套子回复树，返回 `(格式化后的评论节点, 该子树评论总数)`
fn format_comment_tree(c: &Value, anchor: Option<&Value>) -> (Value, usize) {
    let mut total = 1usize;
    let replies: Vec<Value> = c["comments"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .map(|reply| {
                    let (node, count) = format_comment_tree(reply, None);
                    total += count;
                    node
                })
                .collect()
        })
        .unwrap_or_default();

    let mut obj = json!({
        "id": c["id"],
        "version": c["version"],
        "author": c["author"]["displayName"],
        "text": c["text"],
        "created": c["createdDate"],
        "replies": replies,
    });

    if let Some(a) = anchor {
        obj["file_path"] = json!(a["path"].as_str());
        obj["line"] = a["line"].clone();
    }

    (obj, total)
}

/// 从 Bitbucket PR API 响应 (包含 values 数组) 提取规范化的 PR 列表
fn extract_prs_list(raw: &Value, base_url: &str, default_repo: Option<(&str, &str)>) -> Vec<Value> {
    raw["values"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .map(|item| {
                    let id = item["id"].as_i64().unwrap_or(0);
                    let title = item["title"].as_str().unwrap_or("");
                    let state = item["state"].as_str().unwrap_or("");
                    let author_uname = item["author"]["user"]["name"].as_str().unwrap_or("");
                    let author_dname = item["author"]["user"]["displayName"].as_str().unwrap_or("");
                    let from_branch = item["fromRef"]["displayId"].as_str().unwrap_or("");
                    let to_branch = item["toRef"]["displayId"].as_str().unwrap_or("");
                    let created_date = item["createdDate"].as_i64().unwrap_or(0);
                    let updated_date = item["updatedDate"].as_i64().unwrap_or(0);

                    let p = default_repo
                        .map(|(p, _)| p)
                        .or_else(|| item["toRef"]["repository"]["project"]["key"].as_str())
                        .or_else(|| item["fromRef"]["repository"]["project"]["key"].as_str())
                        .unwrap_or("");
                    let r = default_repo
                        .map(|(_, r)| r)
                        .or_else(|| item["toRef"]["repository"]["slug"].as_str())
                        .or_else(|| item["fromRef"]["repository"]["slug"].as_str())
                        .unwrap_or("");

                    let web_url = if !p.is_empty() && !r.is_empty() {
                        format!("{}/projects/{}/repos/{}/pull-requests/{}", base_url, p, r, id)
                    } else {
                        item["links"]["self"][0]["href"].as_str().unwrap_or("").to_string()
                    };

                    json!({
                        "id": id,
                        "title": title,
                        "state": state,
                        "project": p,
                        "repo": r,
                        "author": {
                            "username": author_uname,
                            "displayName": author_dname,
                            "mention_syntax": format_bitbucket_mention(author_uname),
                        },
                        "from_branch": from_branch,
                        "to_branch": to_branch,
                        "created_date": created_date,
                        "updated_date": updated_date,
                        "url": web_url,
                    })
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default()
}

/// 校验分支名是否符合 Bitbucket Default Reviewers 的 RefMatcher 条件规则
fn matches_ref_matcher(matcher: &Value, branch_name: &str) -> bool {
    let m_type = matcher["type"]["id"].as_str().unwrap_or("");
    let m_id = matcher["id"].as_str().unwrap_or("");
    let m_display = matcher["displayId"].as_str().unwrap_or("");

    match m_type {
        "ANY_REF" => true,
        "BRANCH" => {
            m_id == format!("refs/heads/{}", branch_name) || m_display == branch_name
        }
        "MODEL_CATEGORY" => {
            let cat = m_id.to_lowercase();
            let b_lower = branch_name.to_lowercase();
            b_lower.starts_with(&cat) || b_lower.contains(&format!("/{}/", cat)) || b_lower.contains(&format!("/{}", cat))
        }
        "PATTERN" => {
            if m_display == "*" {
                true
            } else {
                let pat_clean = m_display.replace('*', "");
                branch_name.contains(&pat_clean)
            }
        }
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn test_matches_ref_matcher() {
        let any_ref = json!({ "type": { "id": "ANY_REF" } });
        assert!(matches_ref_matcher(&any_ref, "feature/test"));

        let branch_ref = json!({
            "type": { "id": "BRANCH" },
            "id": "refs/heads/master",
            "displayId": "master"
        });
        assert!(matches_ref_matcher(&branch_ref, "master"));
        assert!(!matches_ref_matcher(&branch_ref, "release/6.2.0"));

        let model_category = json!({
            "type": { "id": "MODEL_CATEGORY" },
            "id": "RELEASE",
            "displayId": "Release"
        });
        assert!(matches_ref_matcher(&model_category, "release/6.2.0"));
        assert!(!matches_ref_matcher(&model_category, "master"));
    }
}
