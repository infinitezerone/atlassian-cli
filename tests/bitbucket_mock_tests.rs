use atlassian_cli::bitbucket::{Bitbucket, CommentPrArgs, DiffPrArgs};
use atlassian_cli::http::HttpClient;
use atlassian_cli::module::WritePolicy;
use serde_json::json;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[tokio::test]
async fn test_mock_bitbucket_diff_stat() {
    let mock_server = MockServer::start().await;

    let changes_raw = json!({
        "values": [
            {
                "path": { "toString": "src/lib.rs" },
                "type": "MODIFY",
                "percentUnchanged": 85
            }
        ]
    });

    Mock::given(method("GET"))
        .and(path("/rest/api/1.0/projects/PROJ/repos/repo/pull-requests/42/changes"))
        .respond_with(ResponseTemplate::new(200).set_body_json(changes_raw))
        .mount(&mock_server)
        .await;

    let http = HttpClient::new(mock_server.uri(), "token", false).unwrap();
    let bitbucket = Bitbucket::new(http, WritePolicy { dry_run: false, confirm: true });

    let args = DiffPrArgs {
        project: Some("PROJ".to_string()),
        repo: Some("repo".to_string()),
        id_or_url: "42".to_string(),
        stat: true,
        file: None,
        max_lines: 100,
        offset: 0,
    };

    let res = bitbucket.get_pr_diff(&args).await.unwrap();
    assert_eq!(res["stat_only"], true);
    assert_eq!(res["changed_files_count"], 1);
    assert_eq!(res["files"][0]["path"], "src/lib.rs");
    assert_eq!(res["files"][0]["type"], "MODIFY");
}

#[tokio::test]
async fn test_mock_bitbucket_add_line_comment() {
    let mock_server = MockServer::start().await;
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let pr_id = format!("{}", nanos % 1000000);
    let comments_path = format!("/rest/api/1.0/projects/PROJ/repos/repo/pull-requests/{}/comments", pr_id);

    Mock::given(method("POST"))
        .and(path(comments_path))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!({
            "id": 8888,
            "text": "Please add unit test here",
            "author": { "displayName": "Reviewer" },
            "commentAnchor": {
                "path": "src/main.rs",
                "line": 42,
                "lineType": "ADDED",
                "fileType": "TO"
            }
        })))
        .mount(&mock_server)
        .await;

    let http = HttpClient::new(mock_server.uri(), "token", false).unwrap();
    let bitbucket = Bitbucket::new(http, WritePolicy { dry_run: false, confirm: true });

    let args = CommentPrArgs {
        project: Some("PROJ".to_string()),
        repo: Some("repo".to_string()),
        id_or_url: pr_id,
        body_pos: Some("Please add unit test here".to_string()),
        body: None,
        file: Some("src/main.rs".to_string()),
        line: Some(42),
        line_type: "ADDED".to_string(),
        file_type: "TO".to_string(),
        parent: None,
    };

    let res = bitbucket.add_pr_comment(&args).await.unwrap();
    assert_eq!(res["status"], "success");
    assert_eq!(res["comment_id"], 8888);
    assert_eq!(res["anchor"]["file_path"], "src/main.rs");
    assert_eq!(res["anchor"]["line"], 42);
    assert_eq!(res["anchor"]["line_type"], "ADDED");
}

#[tokio::test]
async fn test_mock_bitbucket_list_prs_dashboard() {
    use atlassian_cli::bitbucket::ListPrsArgs;
    use wiremock::matchers::query_param;

    let mock_server = MockServer::start().await;

    let dashboard_raw = json!({
        "size": 1,
        "limit": 10,
        "isLastPage": true,
        "values": [
            {
                "id": 101,
                "title": "Fix token memory leak",
                "state": "OPEN",
                "author": {
                    "user": {
                        "name": "john.doe",
                        "displayName": "John Doe"
                    }
                },
                "fromRef": {
                    "displayId": "feature/fix-leak",
                    "repository": {
                        "slug": "app-android",
                        "project": { "key": "MOBILE" }
                    }
                },
                "toRef": {
                    "displayId": "main",
                    "repository": {
                        "slug": "app-android",
                        "project": { "key": "MOBILE" }
                    }
                },
                "createdDate": 1700000000000_i64,
                "updatedDate": 1700000005000_i64,
                "links": {
                    "self": [{ "href": "http://127.0.0.1/projects/MOBILE/repos/app-android/pull-requests/101" }]
                }
            }
        ]
    });

    Mock::given(method("GET"))
        .and(path("/rest/api/1.0/dashboard/pull-requests"))
        .and(query_param("state", "OPEN"))
        .and(query_param("role", "AUTHOR"))
        .and(query_param("limit", "10"))
        .respond_with(ResponseTemplate::new(200).set_body_json(dashboard_raw))
        .mount(&mock_server)
        .await;

    let http = HttpClient::new(mock_server.uri(), "token", false).unwrap();
    let bitbucket = Bitbucket::new(http, WritePolicy { dry_run: false, confirm: true });

    let args = ListPrsArgs {
        project: None,
        repo: None,
        url: None,
        state: "OPEN".to_string(),
        role: "AUTHOR".to_string(),
        limit: 10,
    };

    let res = bitbucket.list_prs(&args).await.unwrap();
    assert_eq!(res["mode"], "dashboard");
    assert_eq!(res["role"], "AUTHOR");
    assert_eq!(res["count"], 1);
    assert_eq!(res["pull_requests"][0]["id"], 101);
    assert_eq!(res["pull_requests"][0]["project"], "MOBILE");
    assert_eq!(res["pull_requests"][0]["repo"], "app-android");
    assert_eq!(res["pull_requests"][0]["author"]["username"], "john.doe");
    assert_eq!(res["pull_requests"][0]["author"]["mention_syntax"], "@\"john.doe\"");
}

#[tokio::test]
async fn test_mock_bitbucket_list_prs_repo() {
    use atlassian_cli::bitbucket::ListPrsArgs;
    use wiremock::matchers::query_param;

    let mock_server = MockServer::start().await;

    let repo_prs_raw = json!({
        "values": [
            {
                "id": 55,
                "title": "Upgrade dependencies",
                "state": "OPEN",
                "author": {
                    "user": {
                        "name": "jane.smith",
                        "displayName": "Jane Smith"
                    }
                },
                "fromRef": { "displayId": "chore/deps" },
                "toRef": { "displayId": "main" },
                "createdDate": 1700000000000_i64,
                "updatedDate": 1700000005000_i64,
                "links": {
                    "self": [{ "href": "http://127.0.0.1/projects/CORE/repos/backend/pull-requests/55" }]
                }
            }
        ]
    });

    Mock::given(method("GET"))
        .and(path("/rest/api/1.0/projects/CORE/repos/backend/pull-requests"))
        .and(query_param("state", "OPEN"))
        .and(query_param("limit", "5"))
        .respond_with(ResponseTemplate::new(200).set_body_json(repo_prs_raw))
        .mount(&mock_server)
        .await;

    let http = HttpClient::new(mock_server.uri(), "token", false).unwrap();
    let bitbucket = Bitbucket::new(http, WritePolicy { dry_run: false, confirm: true });

    let args = ListPrsArgs {
        project: Some("CORE".to_string()),
        repo: Some("backend".to_string()),
        url: None,
        state: "OPEN".to_string(),
        role: "AUTHOR".to_string(),
        limit: 5,
    };

    let res = bitbucket.list_prs(&args).await.unwrap();
    assert_eq!(res["mode"], "repository");
    assert_eq!(res["project"], "CORE");
    assert_eq!(res["repo"], "backend");
    assert_eq!(res["count"], 1);
    assert_eq!(res["pull_requests"][0]["id"], 55);
    assert_eq!(res["pull_requests"][0]["author"]["username"], "jane.smith");
}

#[tokio::test]
async fn test_mock_bitbucket_create_pr_with_url() {
    use atlassian_cli::bitbucket::CreatePrArgs;

    let mock_server = MockServer::start().await;
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let title = format!("Fix auth race condition {}", nanos);
    let from_branch = format!("feature/race-fix-{}", nanos);

    let create_resp = json!({
        "id": 99,
        "title": title,
        "state": "OPEN",
        "fromRef": { "displayId": from_branch },
        "toRef": { "displayId": "main" },
        "reviewers": [
            { "user": { "name": "lead.dev", "displayName": "Lead Dev" } }
        ],
        "links": {
            "self": [{ "href": "http://127.0.0.1/projects/PROJ/repos/app/pull-requests/99" }]
        }
    });

    Mock::given(method("POST"))
        .and(path("/rest/api/1.0/projects/PROJ/repos/app/pull-requests"))
        .respond_with(ResponseTemplate::new(201).set_body_json(create_resp))
        .mount(&mock_server)
        .await;

    let http = HttpClient::new(mock_server.uri(), "token", false).unwrap();
    let bitbucket = Bitbucket::new(http, WritePolicy { dry_run: false, confirm: true });

    let args = CreatePrArgs {
        project: None,
        repo: None,
        url: Some("https://gitpub.example.com/projects/PROJ/repos/app".to_string()),
        title: title.clone(),
        description: "Addresses race condition on login".to_string(),
        from: from_branch,
        to: "main".to_string(),
        reviewers: Some("lead.dev".to_string()),
        no_default_reviewers: true,
    };

    let res = bitbucket.create_pr(&args).await.unwrap();
    assert_eq!(res["status"], "success");
    assert_eq!(res["pr_id"], 99);
    assert_eq!(res["title"], title);
    assert_eq!(res["reviewers_count"], 1);
    assert_eq!(res["reviewers"][0]["username"], "lead.dev");
    assert_eq!(res["reviewers"][0]["mention_syntax"], "@\"lead.dev\"");
}

#[tokio::test]
async fn test_mock_bitbucket_update_pr_comment() {
    use atlassian_cli::bitbucket::CommentUpdatePrArgs;

    let mock_server = MockServer::start().await;
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let comment_id = (nanos % 1000000) as u64;
    let text = format!("Updated comment text {}", nanos);

    // 1. Mock GET comment (for automatic version resolution)
    Mock::given(method("GET"))
        .and(path(format!("/rest/api/1.0/projects/PROJ/repos/app/pull-requests/42/comments/{}", comment_id)))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": comment_id,
            "version": 3,
            "text": "Old text",
            "author": { "displayName": "Reviewer" }
        })))
        .mount(&mock_server)
        .await;

    // 2. Mock PUT comment
    Mock::given(method("PUT"))
        .and(path(format!("/rest/api/1.0/projects/PROJ/repos/app/pull-requests/42/comments/{}", comment_id)))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": comment_id,
            "version": 4,
            "text": text,
            "author": { "displayName": "Reviewer" }
        })))
        .mount(&mock_server)
        .await;

    let http = HttpClient::new(mock_server.uri(), "token", false).unwrap();
    let bitbucket = Bitbucket::new(http, WritePolicy { dry_run: false, confirm: true });

    let args = CommentUpdatePrArgs {
        project: None,
        repo: None,
        id_or_url: "https://gitpub.example.com/projects/PROJ/repos/app/pull-requests/42".to_string(),
        comment_id,
        body_pos: None,
        body: Some(text.clone()),
        version: None, // Test auto-version detection!
    };

    let res = bitbucket.update_pr_comment(&args).await.unwrap();
    assert_eq!(res["status"], "success");
    assert_eq!(res["comment_id"], comment_id);
    assert_eq!(res["version"], 4);
    assert_eq!(res["text"], text);
}

#[tokio::test]
async fn test_mock_bitbucket_delete_pr_comment() {
    use atlassian_cli::bitbucket::CommentDeletePrArgs;
    use wiremock::matchers::query_param;

    let mock_server = MockServer::start().await;
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let comment_id = (nanos % 1000000) as u64;

    // 1. Mock GET comment (for automatic version resolution)
    Mock::given(method("GET"))
        .and(path(format!("/rest/api/1.0/projects/PROJ/repos/app/pull-requests/42/comments/{}", comment_id)))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": comment_id,
            "version": 1,
            "text": "Comment to delete",
            "author": { "displayName": "Reviewer" }
        })))
        .mount(&mock_server)
        .await;

    // 2. Mock DELETE comment
    Mock::given(method("DELETE"))
        .and(path(format!("/rest/api/1.0/projects/PROJ/repos/app/pull-requests/42/comments/{}", comment_id)))
        .and(query_param("version", "1"))
        .respond_with(ResponseTemplate::new(204))
        .mount(&mock_server)
        .await;

    let http = HttpClient::new(mock_server.uri(), "token", false).unwrap();
    let bitbucket = Bitbucket::new(http, WritePolicy { dry_run: false, confirm: true });

    let args = CommentDeletePrArgs {
        project: Some("PROJ".to_string()),
        repo: Some("app".to_string()),
        id_or_url: "42".to_string(),
        comment_id,
        version: None, // Test auto-version detection!
    };

    let res = bitbucket.delete_pr_comment(&args).await.unwrap();
    assert_eq!(res["status"], "success");
    assert_eq!(res["comment_id"], comment_id);
    assert_eq!(res["pr_id"], "42");
}

#[tokio::test]
async fn test_mock_bitbucket_update_pr() {
    use atlassian_cli::bitbucket::UpdatePrArgs;

    let mock_server = MockServer::start().await;
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let new_title = format!("Updated PR Title {}", nanos);
    let new_desc = format!("Updated PR Description {}", nanos);

    // 1. Mock GET PR (for automatic version and existing fields resolution)
    Mock::given(method("GET"))
        .and(path("/rest/api/1.0/projects/PROJ/repos/app/pull-requests/42"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": 42,
            "version": 5,
            "title": "Old PR Title",
            "description": "Old PR Description",
            "reviewers": [
                { "user": { "name": "existing.reviewer", "displayName": "Existing Reviewer" } }
            ]
        })))
        .mount(&mock_server)
        .await;

    // 2. Mock PUT PR
    Mock::given(method("PUT"))
        .and(path("/rest/api/1.0/projects/PROJ/repos/app/pull-requests/42"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": 42,
            "version": 6,
            "title": new_title,
            "description": new_desc,
            "state": "OPEN",
            "reviewers": [
                { "user": { "name": "existing.reviewer", "displayName": "Existing Reviewer" } }
            ],
            "links": {
                "self": [{ "href": "http://127.0.0.1/projects/PROJ/repos/app/pull-requests/42" }]
            }
        })))
        .mount(&mock_server)
        .await;

    let http = HttpClient::new(mock_server.uri(), "token", false).unwrap();
    let bitbucket = Bitbucket::new(http, WritePolicy { dry_run: false, confirm: true });

    let args = UpdatePrArgs {
        project: None,
        repo: None,
        id_or_url: "https://gitpub.example.com/projects/PROJ/repos/app/pull-requests/42".to_string(),
        title: Some(new_title.clone()),
        description: Some(new_desc.clone()),
        version: None, // Auto fetch version 5!
        reviewers: None, // Preserve existing reviewers!
    };

    let res = bitbucket.update_pr(&args).await.unwrap();
    assert_eq!(res["status"], "success");
    assert_eq!(res["pr_id"], 42);
    assert_eq!(res["version"], 6);
    assert_eq!(res["title"], new_title);
    assert_eq!(res["description"], new_desc);
    assert_eq!(res["reviewers_count"], 1);
}

#[tokio::test]
async fn test_mock_bitbucket_comments_pr_with_nested_replies() {
    use atlassian_cli::bitbucket::GetPrArgs;
    use wiremock::matchers::query_param;

    let mock_server = MockServer::start().await;

    // 1. Mock activities: only returns top-level COMMENTED items (without nested replies)
    Mock::given(method("GET"))
        .and(path("/rest/api/1.0/projects/PROJ/repos/app/pull-requests/2529/activities"))
        .and(query_param("limit", "100"))
        .and(query_param("start", "0"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "isLastPage": true,
            "values": [
                {
                    "action": "COMMENTED",
                    "comment": {
                        "id": 2496271,
                        "version": 0,
                        "author": { "displayName": "Author A" },
                        "text": "Top-level inline comment",
                        "createdDate": 1700000000000_i64
                    },
                    "commentAnchor": {
                        "path": "src/main.rs",
                        "line": 12
                    }
                },
                {
                    "action": "APPROVED"
                },
                {
                    "action": "COMMENTED",
                    "comment": {
                        "id": 2496491,
                        "version": 0,
                        "author": { "displayName": "Author B" },
                        "text": "Top-level summary comment",
                        "createdDate": 1700000001000_i64
                    },
                    "commentAnchor": null
                }
            ]
        })))
        .mount(&mock_server)
        .await;

    // 2. Mock GET /comments/{cid} for 2496271 (contains nested reply 2595092 and 2nd-level reply)
    Mock::given(method("GET"))
        .and(path("/rest/api/1.0/projects/PROJ/repos/app/pull-requests/2529/comments/2496271"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": 2496271,
            "version": 0,
            "author": { "displayName": "Author A" },
            "text": "Top-level inline comment",
            "createdDate": 1700000000000_i64,
            "comments": [
                {
                    "id": 2595092,
                    "version": 0,
                    "author": { "displayName": "Author C" },
                    "text": "Nested reply 1",
                    "createdDate": 1700000002000_i64,
                    "comments": [
                        {
                            "id": 2595100,
                            "version": 0,
                            "author": { "displayName": "Author A" },
                            "text": "Nested reply 2",
                            "createdDate": 1700000003000_i64,
                            "comments": []
                        }
                    ]
                }
            ]
        })))
        .mount(&mock_server)
        .await;

    // 3. Mock GET /comments/{cid} for 2496491 (no replies)
    Mock::given(method("GET"))
        .and(path("/rest/api/1.0/projects/PROJ/repos/app/pull-requests/2529/comments/2496491"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": 2496491,
            "version": 0,
            "author": { "displayName": "Author B" },
            "text": "Top-level summary comment",
            "createdDate": 1700000001000_i64,
            "comments": []
        })))
        .mount(&mock_server)
        .await;

    let http = HttpClient::new(mock_server.uri(), "token", false).unwrap();
    let bitbucket = Bitbucket::new(http, WritePolicy { dry_run: false, confirm: true });

    let args = GetPrArgs {
        project: Some("PROJ".to_string()),
        repo: Some("app".to_string()),
        id_or_url: "2529".to_string(),
    };

    let res = bitbucket.get_pr_comments(&args).await.unwrap();
    assert_eq!(res["comments_count"], 2);
    assert_eq!(res["total_comments_count"], 4);

    assert_eq!(res["comments"][0]["id"], 2496271);
    assert_eq!(res["comments"][0]["file_path"], "src/main.rs");
    assert_eq!(res["comments"][0]["line"], 12);
    assert_eq!(res["comments"][0]["replies"][0]["id"], 2595092);
    assert_eq!(res["comments"][0]["replies"][0]["text"], "Nested reply 1");
    assert_eq!(res["comments"][0]["replies"][0]["replies"][0]["id"], 2595100);
    assert_eq!(res["comments"][0]["replies"][0]["replies"][0]["text"], "Nested reply 2");

    assert_eq!(res["comments"][1]["id"], 2496491);
    assert!(res["comments"][1]["file_path"].is_null());
    assert_eq!(res["comments"][1]["replies"].as_array().unwrap().len(), 0);
}

#[tokio::test]
async fn test_mock_bitbucket_reply_and_react_comment() {
    use atlassian_cli::bitbucket::CommentReactPrArgs;
    use wiremock::matchers::body_json;

    let mock_server = MockServer::start().await;
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let comment_id = (nanos % 1000000) as u64;
    let reply_text = format!("Got it, thanks! {}", nanos);

    // 1. Mock POST reply comment with parent
    Mock::given(method("POST"))
        .and(path("/rest/api/1.0/projects/PROJ/repos/app/pull-requests/100/comments"))
        .and(body_json(json!({
            "text": reply_text,
            "parent": { "id": comment_id }
        })))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!({
            "id": comment_id + 1,
            "version": 0,
            "text": reply_text,
            "author": { "displayName": "Dev" }
        })))
        .mount(&mock_server)
        .await;

    // 2. Mock PUT reaction
    Mock::given(method("PUT"))
        .and(path(format!("/rest/comment-likes/latest/projects/PROJ/repos/app/pull-requests/100/comments/{}/reactions/thumbsup", comment_id)))
        .respond_with(ResponseTemplate::new(204))
        .mount(&mock_server)
        .await;

    // 3. Mock DELETE reaction
    Mock::given(method("DELETE"))
        .and(path(format!("/rest/comment-likes/latest/projects/PROJ/repos/app/pull-requests/100/comments/{}/reactions/heart", comment_id)))
        .respond_with(ResponseTemplate::new(204))
        .mount(&mock_server)
        .await;

    let http = HttpClient::new(mock_server.uri(), "token", false).unwrap();
    let bitbucket = Bitbucket::new(http, WritePolicy { dry_run: false, confirm: true });

    let reply_args = CommentPrArgs {
        project: Some("PROJ".to_string()),
        repo: Some("app".to_string()),
        id_or_url: "100".to_string(),
        body_pos: None,
        body: Some(reply_text),
        file: None,
        line: None,
        line_type: "ADDED".to_string(),
        file_type: "TO".to_string(),
        parent: Some(comment_id),
    };
    let reply_res = bitbucket.add_pr_comment(&reply_args).await.unwrap();
    assert_eq!(reply_res["status"], "success");
    assert_eq!(reply_res["comment_id"], comment_id + 1);

    let add_react = CommentReactPrArgs {
        project: None,
        repo: None,
        id_or_url: format!("https://gitpub.example.com/projects/PROJ/repos/app/pull-requests/100/overview?commentId={}", comment_id),
        comment_id,
        emoticon_pos: None,
        emoticon: None, // defaults to thumbsup
        remove: false,
    };
    let add_res = bitbucket.react_pr_comment(&add_react).await.unwrap();
    assert_eq!(add_res["status"], "success");
    assert_eq!(add_res["action"], "added");
    assert_eq!(add_res["emoticon"], "thumbsup");

    let del_react = CommentReactPrArgs {
        project: Some("PROJ".to_string()),
        repo: Some("app".to_string()),
        id_or_url: "100".to_string(),
        comment_id,
        emoticon_pos: Some("heart".to_string()),
        emoticon: None,
        remove: true,
    };
    let del_res = bitbucket.react_pr_comment(&del_react).await.unwrap();
    assert_eq!(del_res["status"], "success");
    assert_eq!(del_res["action"], "removed");
    assert_eq!(del_res["emoticon"], "heart");
}




