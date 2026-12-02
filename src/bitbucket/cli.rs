use clap::{Args, Subcommand};

#[derive(Args)]
pub struct ListPrsArgs {
    /// Bitbucket Project 名 (若未指定且未提供 --url，则查询全局个人 PR 仪表盘)
    #[arg(long, short = 'p', alias = "proj")]
    pub project: Option<String>,
    /// Bitbucket Repo 名 (若未指定且未提供 --url，则查询全局个人 PR 仪表盘)
    #[arg(long, short = 'r', alias = "repository")]
    pub repo: Option<String>,
    /// 仓库网页 URL (例如 https://bitbucket.example.com/projects/PROJ/repos/my-repo)
    #[arg(long)]
    pub url: Option<String>,
    /// PR 状态 (默认 OPEN，可选 OPEN / MERGED / DECLINED / ALL)
    #[arg(long, default_value = "OPEN")]
    pub state: String,
    /// 个人 PR 角色过滤 (在未指定仓库的全局仪表盘模式下生效，默认 AUTHOR，可选 AUTHOR / REVIEWER / PARTICIPANT)
    #[arg(long, default_value = "AUTHOR")]
    pub role: String,
    /// 最多返回条数 (默认 10)
    #[arg(long, default_value_t = 10)]
    pub limit: u32,
}

#[derive(Args)]
pub struct CommentPrArgs {
    /// Bitbucket Project 名 (若传入完整 PR 网页 URL 则自动从 URL 解析)
    #[arg(long, short = 'p', alias = "proj")]
    pub project: Option<String>,
    /// Bitbucket Repo 名 (若传入完整 PR 网页 URL 则自动从 URL 解析)
    #[arg(long, short = 'r', alias = "repository")]
    pub repo: Option<String>,
    /// PR ID 或完整 PR 网页 URL (例如 2420 或网页链接)
    pub id_or_url: String,
    /// 评论文本内容 (位置参数)
    #[arg(value_name = "BODY", allow_hyphen_values = true)]
    pub body_pos: Option<String>,
    /// 评论文本内容 (命名参数，别名 --body, -b, --text, --comment)
    #[arg(long, short = 'b', alias = "text", alias = "comment", allow_hyphen_values = true)]
    pub body: Option<String>,
    /// 行内评论的目标文件相对路径 (如 src/main.rs，不指定则为 PR 全局评论)
    #[arg(long, short = 'f', alias = "path")]
    pub file: Option<String>,
    /// 行内评论的目标代码行号 (如 42)
    #[arg(long, short = 'l')]
    pub line: Option<u32>,
    /// 目标代码行的 Diff 类型 (默认 ADDED，可选 ADDED / REMOVED / CONTEXT)
    #[arg(long, default_value = "ADDED")]
    pub line_type: String,
    /// 目标文件视角 (默认 TO 表示修改后的目标文件，FROM 表示修改前)
    #[arg(long, default_value = "TO")]
    pub file_type: String,
    /// 回复指定评论的父评论 ID (传入后将作为该评论的嵌套子回复发布)
    #[arg(long, alias = "reply-to", alias = "parent-id")]
    pub parent: Option<u64>,
}

impl CommentPrArgs {
    pub fn get_text(&self) -> Result<&str, crate::error::AppError> {
        self.body
            .as_deref()
            .or(self.body_pos.as_deref())
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| crate::error::AppError::param_invalid("缺少 PR 评论正文内容 (请通过位置参数或 --body / --text 传入)"))
    }
}

#[derive(Args)]
pub struct CreatePrArgs {
    /// Bitbucket Project 名 (例如 PROJ，若提供 --url 则可省略)
    #[arg(long, short = 'p', alias = "proj")]
    pub project: Option<String>,
    /// Bitbucket Repo 名 (例如 my-repo，若提供 --url 则可省略)
    #[arg(long, short = 'r', alias = "repository")]
    pub repo: Option<String>,
    /// 仓库网页 URL (例如 https://bitbucket.example.com/projects/PROJ/repos/my-repo)
    #[arg(long)]
    pub url: Option<String>,
    /// PR 标题/概要 (Summary)
    #[arg(long, short = 't', alias = "summary", allow_hyphen_values = true)]
    pub title: String,
    /// PR 详细描述 (Description)
    #[arg(long, short = 'd', alias = "desc", alias = "body", default_value = "", allow_hyphen_values = true)]
    pub description: String,
    /// 源分支名 (如 feature/add-login)
    #[arg(long, short = 'f', alias = "source", alias = "src", alias = "from-branch")]
    pub from: String,
    /// 目标分支名 (如 main 或 release/6.2.0)
    #[arg(long, alias = "target", alias = "dest", alias = "to-branch")]
    pub to: String,
    /// 手动指定的额外 Reviewer 用户名列表 (英文逗号分隔，如 "john.doe, jane.smith" 或 @"john.doe")
    #[arg(long, alias = "reviewer")]
    pub reviewers: Option<String>,
    /// 不自动加载 Bitbucket 网页端预设的 Default Reviewers (默认 false，即自动包含预设)
    #[arg(long, default_value_t = false)]
    pub no_default_reviewers: bool,
}

#[derive(Args)]
pub struct GetPrArgs {
    /// Bitbucket Project 名 (例如 PROJ，若传入完整 PR 网页 URL 则自动从 URL 解析)
    #[arg(long)]
    pub project: Option<String>,
    /// Bitbucket Repo 名 (例如 my-repo，若传入完整 PR 网页 URL 则自动从 URL 解析)
    #[arg(long)]
    pub repo: Option<String>,
    /// PR ID 或完整 PR 网页 URL (例如 2420 或 https://gitpub.../pull-requests/2420/overview)
    pub id_or_url: String,
}

#[derive(Args)]
pub struct DiffPrArgs {
    /// Bitbucket Project 名 (例如 PROJ，若传入完整 PR 网页 URL 则自动从 URL 解析)
    #[arg(long)]
    pub project: Option<String>,
    /// Bitbucket Repo 名 (例如 my-repo，若传入完整 PR 网页 URL 则自动从 URL 解析)
    #[arg(long)]
    pub repo: Option<String>,
    /// PR ID 或完整 PR 网页 URL (例如 2420 或 https://gitpub.../pull-requests/2420/overview)
    pub id_or_url: String,
    /// 仅返回变更文件路径与增减行统计大纲 (--stat)，不输出庞大 Diff 正文 (极度省 Token)
    #[arg(long, short = 's')]
    pub stat: bool,
    /// 仅提取并查看指定单文件的 Diff 内容 (如 src/main.rs)
    #[arg(long, short = 'f')]
    pub file: Option<String>,
    /// 最大输出 Diff 行数限制 (默认 1000，设为 0 表示不限制)
    #[arg(long, default_value_t = 1000)]
    pub max_lines: usize,
    /// 行起始偏移量 (用于超长 Diff 续读)
    #[arg(long, default_value_t = 0)]
    pub offset: usize,
}

#[derive(Args)]
pub struct CommentUpdatePrArgs {
    /// Bitbucket Project 名 (若传入完整 PR 网页 URL 则自动从 URL 解析)
    #[arg(long, short = 'p', alias = "proj")]
    pub project: Option<String>,
    /// Bitbucket Repo 名 (若传入完整 PR 网页 URL 则自动从 URL 解析)
    #[arg(long, short = 'r', alias = "repository")]
    pub repo: Option<String>,
    /// PR ID 或完整 PR 网页 URL (例如 2420 或网页链接)
    pub id_or_url: String,
    /// 评论 ID (通过 bitbucket comments-pr 获取)
    pub comment_id: u64,
    /// 修改后的评论文本内容 (位置参数)
    #[arg(value_name = "BODY", allow_hyphen_values = true)]
    pub body_pos: Option<String>,
    /// 修改后的评论文本内容 (命名参数，别名 --body, -b, --text, --comment)
    #[arg(long, short = 'b', alias = "text", alias = "comment", allow_hyphen_values = true)]
    pub body: Option<String>,
    /// 评论版本号 (可选，若不传则自动通过 API 查询当前最新版本号)
    #[arg(long, short = 'v', alias = "ver")]
    pub version: Option<u64>,
}

impl CommentUpdatePrArgs {
    pub fn get_text(&self) -> Result<&str, crate::error::AppError> {
        self.body
            .as_deref()
            .or(self.body_pos.as_deref())
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| {
                crate::error::AppError::param_invalid(
                    "缺少修改后的 PR 评论正文内容 (请通过位置参数或 --body / --text 传入)",
                )
            })
    }
}

#[derive(Args)]
pub struct CommentDeletePrArgs {
    /// Bitbucket Project 名 (若传入完整 PR 网页 URL 则自动从 URL 解析)
    #[arg(long, short = 'p', alias = "proj")]
    pub project: Option<String>,
    /// Bitbucket Repo 名 (若传入完整 PR 网页 URL 则自动从 URL 解析)
    #[arg(long, short = 'r', alias = "repository")]
    pub repo: Option<String>,
    /// PR ID 或完整 PR 网页 URL (例如 2420 或网页链接)
    pub id_or_url: String,
    /// 评论 ID (通过 bitbucket comments-pr 获取)
    pub comment_id: u64,
    /// 评论版本号 (可选，若不传则自动通过 API 查询当前最新版本号)
    #[arg(long, short = 'v', alias = "ver")]
    pub version: Option<u64>,
}

#[derive(Args)]
pub struct UpdatePrArgs {
    /// Bitbucket Project 名 (若传入完整 PR 网页 URL 则自动从 URL 解析)
    #[arg(long, short = 'p', alias = "proj")]
    pub project: Option<String>,
    /// Bitbucket Repo 名 (若传入完整 PR 网页 URL 则自动从 URL 解析)
    #[arg(long, short = 'r', alias = "repository")]
    pub repo: Option<String>,
    /// PR ID 或完整 PR 网页 URL (例如 2420 或网页链接)
    pub id_or_url: String,
    /// 修改后的 PR 标题 (可选)
    #[arg(long, short = 't', alias = "summary", allow_hyphen_values = true)]
    pub title: Option<String>,
    /// 修改后的 PR 详细描述 (可选)
    #[arg(long, short = 'd', alias = "desc", alias = "body", allow_hyphen_values = true)]
    pub description: Option<String>,
    /// PR 乐观锁版本号 (可选，若不传则自动通过 API 查询当前最新版本号)
    #[arg(long, short = 'v', alias = "ver")]
    pub version: Option<u64>,
    /// 修改后的 Reviewer 用户名列表 (英文逗号分隔，如 "john.doe, jane.smith" 或 @"john.doe")
    #[arg(long, alias = "reviewer")]
    pub reviewers: Option<String>,
}

#[derive(Args)]
pub struct CommentReactPrArgs {
    /// Bitbucket Project 名 (若传入完整 PR 网页 URL 则自动从 URL 解析)
    #[arg(long, short = 'p', alias = "proj")]
    pub project: Option<String>,
    /// Bitbucket Repo 名 (若传入完整 PR 网页 URL 则自动从 URL 解析)
    #[arg(long, short = 'r', alias = "repository")]
    pub repo: Option<String>,
    /// PR ID 或完整 PR 网页 URL (例如 2420 或网页链接)
    pub id_or_url: String,
    /// 评论 ID (通过 bitbucket comments-pr 获取)
    pub comment_id: u64,
    /// Reaction 表情名称 (位置参数，如 thumbsup / heart / smile / laughing，默认 thumbsup)
    #[arg(value_name = "EMOTICON")]
    pub emoticon_pos: Option<String>,
    /// Reaction 表情名称 (命名参数，别名 --emoji, -e)
    #[arg(long, short = 'e', alias = "emoji")]
    pub emoticon: Option<String>,
    /// 取消/移除该 Reaction 表态 (默认 false 表示添加表态)
    #[arg(long, alias = "delete")]
    pub remove: bool,
}

impl CommentReactPrArgs {
    pub fn get_emoticon(&self) -> String {
        self.emoticon
            .as_deref()
            .or(self.emoticon_pos.as_deref())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("thumbsup")
            .trim_matches(':')
            .to_string()
    }
}

/// Bitbucket 模块的 CLI 子命令
#[derive(Subcommand)]
pub enum BitbucketActions {
    /// 查询 Pull Request 列表 (支持 --project --repo 或直接传入仓库网页 URL)
    ListPrs(ListPrsArgs),
    /// 创建 Pull Request
    CreatePr(CreatePrArgs),
    /// 更新已有 PR 的标题、描述或评审人 (支持直接传入网页 URL)
    #[command(alias = "edit-pr")]
    UpdatePr(UpdatePrArgs),
    /// 获取 PR 详情 (支持直接传入网页 URL)
    GetPr(GetPrArgs),
    /// 查看 PR 代码修改差异与变动文件 (支持 --stat 概览、--file 单文件查看与 --max-lines 截断)
    DiffPr(DiffPrArgs),
    /// 查看 PR 的完整评论讨论树（含顶层评论与逐层嵌套回复，支持直接传入网页 URL）
    CommentsPr(GetPrArgs),
    /// 在 PR 上发表评论 (支持直接传入网页 URL)
    CommentPr(CommentPrArgs),
    /// 修改 PR 上的已有评论 (需先通过 bitbucket comments-pr 获取 comment_id，支持直接传入网页 URL)
    #[command(alias = "comment-update")]
    CommentUpdatePr(CommentUpdatePrArgs),
    /// 删除 PR 上的已有评论 (需先通过 bitbucket comments-pr 获取 comment_id，支持直接传入网页 URL)
    #[command(alias = "comment-delete")]
    CommentDeletePr(CommentDeletePrArgs),
    /// 对 PR 上的已有评论添加或取消 Emoji Reaction 表态 (如 thumbsup / heart，支持直接传入网页 URL)
    #[command(alias = "comment-reaction", alias = "comment-react")]
    CommentReactPr(CommentReactPrArgs),
    /// 批准/同意 PR (Approve Pull Request，支持直接传入网页 URL)
    ApprovePr(GetPrArgs),
    /// 按姓名或邮箱模糊搜索同事 (返回 displayName, email 与防误触 @ 语法 mention_syntax)
    User {
        /// 姓名或邮箱关键字 (如 "john" 或 "john.doe@example.com")
        query: String,
        /// 最多返回条数 (默认 10)
        #[arg(long, default_value_t = 10)]
        limit: u32,
    },
}
