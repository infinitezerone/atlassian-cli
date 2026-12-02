# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

Changelog starts at v0.3.0; earlier v0.2.x history is not recorded here.

## [Unreleased]

## [0.6.2] - 2026-12-02

Bitbucket PR full comment discussion tree, comment replies (`--parent`), and emoji reactions (`comment-react-pr`).

### Added

- **Bitbucket PR Comment Replies (`comment-pr --parent`)**: support replying directly to an existing comment via `--parent <comment_id>` (aliases `--reply-to`, `--parent-id`).
- **Bitbucket PR Comment Reactions (`comment-react-pr`)**: add or remove emoji reactions (e.g. `thumbsup`, `heart`, `smile`, `--remove`) via `/rest/comment-likes/latest/.../reactions/{emoticon}` (aliases `comment-reaction`, `comment-react`).
- **Total Comment Count**: `bitbucket comments-pr` now returns `total_comments_count` alongside `comments_count` and nested `replies` arrays.

### Fixed

- **Bitbucket PR Nested Replies Missing in `comments-pr`**: paginated `/activities` and concurrently fetched `GET /comments/{cid}` (bounded concurrency) to recursively expand nested comment replies that `/activities` omits.
- **Accurate `comments-pr` Help Text**: updated CLI and reference docs to accurately reflect the full comment discussion tree (top-level comments + nested replies).

## [0.6.1] - 2026-11-20

Bitbucket Server / Data Center user mention syntax fix (`@"username"`).

### Fixed

- **Bitbucket Server / Data Center `mention_syntax`**: replaced Bitbucket Cloud syntax (`@{username}`) with Bitbucket Server / Data Center double-quoted mention syntax (`@"username"`) across `list-prs`, `user`, `create-pr`, and `update-pr` responses so usernames containing special characters (`-`, `.`, `@`) render properly as interactive mentions in PR comments and descriptions.
- **Username Sanitizer (`parse_username`)**: added support for stripping `@"username"` delimiters when passing mention strings into structured user parameters (e.g. `--reviewers` or `jira assign`).

## [0.6.0] - 2026-11-09

Confluence structured table mutations (`--set-cell`, `--append-row`), semantic section/table extraction (`--section`, `--table`), user mention preservation, and unified output schema.

### Added

- **Confluence Atomic Table Cell Mutation (`--set-cell`)**: update individual table cells precisely via `--set-cell <ROW_ANCHOR> <COL> <VALUE>` using `quick-xml` byte-offset replacement, preserving the rest of the document untouched without full-page rewrites.
- **Confluence Table Row Appending (`--append-row`)**: append new table rows via `--append-row <TABLE_ANCHOR> <CELL_VALUES...>` without overwriting or reconstructing other rows.
- **Selective Section & Table Extraction (`--section`, `--table`)**: extract only the target heading section (`--section "Comments"`) or target table (`--table "Audits"` or `--table 1`) to dramatically reduce token consumption.
- **Unified Confluence Body Schema**: standardized output schema across plain-text and `--raw` modes by providing `body` and `format` fields alongside legacy `body_text`/`body_html`.
- **Macro Shorthand Expansion**: support convenient shorthands in cell values such as `[Status: Done]`, `[~username]`, and `[Date: 2026-11-09]` with automatic XML escaping.

### Changed

- **Confluence Default Max Characters**: increased `--max-chars` default from 8,000 to 32,000 to handle typical medium-to-large Confluence pages without multi-turn pagination.
- **Structured Markdown Table Rendering**: Confluence HTML storage format tables are now parsed into standard Markdown tables, preserving column alignment, multi-line cell formatting (`<br>` -> `<br>`), and empty cells instead of flattening.

### Fixed

- **User Mention Disappearance**: fixed bug where `<ri:user ri:userkey="...">` and `<ac:link>` user mentions were stripped to blank spaces (`Hi  san,`), properly extracting display names from link body CDATA, falling back to `ri:username` or `[~user:KEY]`.
- **Empty Table Cell Flattening**: fixed table column collapsing and lost empty cells during plain-text conversion.

## [0.5.1] - 2026-08-24

Bitbucket PR metadata update (`update-pr`), PR comment editing (`comment-update-pr`), and PR comment deletion (`comment-delete-pr`).

### Added

- **Bitbucket PR Metadata Update (`update-pr`)**: update PR title, description, and reviewers with automatic field merging (unspecified fields retain their existing server values) and optimistic lock `version` resolution (`PUT /rest/api/1.0/projects/{p}/repos/{r}/pull-requests/{id}`). Alias `edit-pr`.
- **Bitbucket PR Comment Editing (`comment-update-pr`)**: edit PR comments with automatic `version` optimistic lock detection (`PUT /rest/api/1.0/.../comments/{id}`). Alias `comment-update`.
- **Bitbucket PR Comment Deletion (`comment-delete-pr`)**: delete PR comments with automatic `version` resolution (`DELETE /rest/api/1.0/.../comments/{id}?version={version}`). Alias `comment-delete`.
- **Comment Version Exposure**: `bitbucket comments-pr` now returns the `version` field for every comment item.

## [0.5.0] - 2026-08-19

Global PR Dashboard, universal repository URL support, natural language unassignment, and zero-argument personal task search.

### Added

- **Bitbucket Dual-Mode `list-prs`**: when `--project` / `--repo` / `--url` are omitted, `list-prs` automatically queries the user's global personal dashboard (`/rest/api/1.0/dashboard/pull-requests`), defaulting to open PRs created by the user (`role=AUTHOR`). Supports `--role reviewer` (pending reviews) and `--role participant`.
- **Bitbucket `create-pr` URL Support**: `create-pr` now accepts direct browser repository URLs via `--url <URL>`, matching the ergonomics of other Bitbucket commands.
- **Jira Natural Language Unassignment**: `jira assign` now recognizes `unassigned`, `none`, `-1`, and empty string, automatically mapping them to Jira's native unassigned payload `{"name": "-1"}`.
- **Jira Zero-Argument Default Search**: `jira search` without JQL now defaults to querying the current user's unclosed issues (`"assignee = currentUser() AND resolution = Unresolved ORDER BY updated DESC"`).

## [0.4.3] - 2026-08-19

AI Agent skill discovery upgrade, standard Rust library & integration test architecture, and domain file modularization.

### Added

- **AI Intent & Command Router Table**: added high-density bilingual trigger scenarios and a direct colloquial-to-command mapping table in `SKILL.md`, achieving 100% automatic skill awakening across Gemini, Claude Code, Cursor, and Windsurf.
- **Dedicated `tests/` Integration Suite**: migrated all WireMock integration tests into separate files (`tests/http_mock_tests.rs`, `tests/jira_mock_tests.rs`, `tests/confluence_mock_tests.rs`, `tests/bitbucket_mock_tests.rs`) following official Rust Cargo testing conventions.
- **Library Crate Exposure**: introduced `src/lib.rs` and `src/cli.rs`, structuring `atlassian-cli` as a standard dual Library + Binary crate.

### Changed

- **Jira Domain File Modularization**: split monolithic 1800+ line `jira/api.rs` into 6 dedicated domain submodules: `issue.rs`, `comment.rs`, `transition.rs`, `worklog.rs`, `attachment.rs`, and `metadata.rs`.
- **YAML Frontmatter Optimization**: standardized `SKILL.md` frontmatter with `description: >-` folded scalar for flawless multi-agent parser compatibility.

Hardening & reliability release: memory layout optimization, network retry isolation, attachment path traversal protection, WireMock integration test suite, and full docs sanitization.

### Added

- **WireMock Integration Test Suite**: added 9 offline HTTP mock integration tests across `http`, `jira`, `confluence`, and `bitbucket` modules, expanding test suite to 64 automated tests with zero live server dependency.
- **Strict Network Write Isolation**: mutated requests (`POST`, `PUT`, `DELETE`) now use `raw_client` to bypass blind middleware retries, preventing duplicate ticket creation and comments on network drops.
- **Path Traversal Protection**: sanitized downloaded attachment filenames using `Path::file_name()` in both Jira and Confluence attachment endpoints.
- **Audit File Security**: enforced `0600` read/write permissions on Unix for `audit.jsonl`.
- **UTF-8 Char Boundary Safety**: added `is_char_boundary` safety checks before string slicing in prompt injection redactions.

### Changed

- **`AppError` Memory Optimization**: boxed inner error fields into `Box<AppErrorInner>`, reducing struct size from >136 bytes to 16 bytes and optimizing stack memory overhead.
- **Docs & Examples Sanitization**: standardized all CLI documentation, examples, and help messages with clean generic placeholders.

## [0.4.1] - 2026-08-18

WorkBuddy & CodeBuddy ecosystem integration and non-intrusive skill deployment.

### Added

- **WorkBuddy & CodeBuddy Ecosystem Support**: `atlassian-cli skill install` now natively supports `.workbuddy/skills/atlassian-cli` and `.codebuddy/skills/atlassian-cli`.
- **Non-Intrusive Skill Deployment**: `skill install` now performs pre-flight base environment detection, only installing to AI tools that actually exist on the user's system, preventing home directory pollution.

## [0.4.0] - 2026-08-18

AI invocation ergonomics & full Jira lifecycle milestone: dual-mode arguments, 100% invocation accuracy, progressive disclosure Skill, and complete issue lifecycle operations.

### Added

- **Dual-Mode Argument Parsing**: all mutating commands accept both positional arguments and named flags (`--body`, `--text`, `--comment`, `-b`) interchangeably — 100% first-try success rate for AI agents and humans alike.
- **Universal Flag Aliases**: aligned flags across Jira, Bitbucket, and Confluence (`--summary`/`--title`, `--description`/`--body`, `--project`/`--repo`, `--assignee`/`--user`, `--time-spent`/`--time`).
- **Markdown & Dash Immunity**: added `allow_hyphen_values = true` across all text payloads so comments/descriptions starting with `-` (bullet points) or `--` are never mistaken for CLI options.
- **Jira Operations**:
  - `jira comment-update` / `jira comment-delete`: edit or remove existing comments by ID.
  - `jira bulk-create`: create N issues in one `POST /issue/bulk` request from `--summaries` or `--from-file`.
  - `jira clone`: replicate business fields, reset status/assignee, optional `--link` (Cloners) and `--comment` (trace note).
  - `jira projects`: list visible projects with `--query` filter.
  - `jira issue-types`: query project createmeta for valid issue types and subtasks.
  - `jira watchers`: view, add (`--add`), or remove (`--remove`) issue watchers.
  - `jira attachment-delete`: delete issue attachments by ID or filename.
- **Default Token-Economy Output**: default JSON serialization switched to single-line compact JSON (maximum token savings); added global `--pretty` for optional indented human viewing.
- **Skill Progressive Disclosure**: `SKILL.md` slimmed to ~70 lines (golden rules + cheat sheet); deep command manuals moved to `references/` for on-demand loading; added `atlassian-cli skill uninstall`.
- **Tooling & Release**: added `atlassian-cli check-update` command and automated release notes extraction in GitHub Actions.

### Fixed

- Fixed parallel test teardown in idempotency tests to prevent cross-test environment variable pollution.
- `install_skill` writes `references/` before `SKILL.md` for transactional upgrade safety.

## [0.3.0] - 2026-08-17

AI-first architecture release: write guards, idempotency, audit trail, context economy & custom fields.

### Added

- **Security**: sanitize server-controlled text (prompt-injection masking, control-char stripping, `"sanitized": true` marker); structured error codes (`AUTH_EXPIRED`/`PERMISSION_DENIED`/`NOT_FOUND`/`PARAM_INVALID`/`CONFIG_MISSING`/`HTTP_ERROR`) with granular exit codes (2/3/10/11/20/1) and `suggestion`/`suggested_command`.
- **Write safety**: global `--dry-run` / `--confirm` — all write operations refuse to execute without `--confirm` (exit 2); zero-side-effect previews; `ATLASSIAN_CLI_ALLOW_UNCONFIRMED=1` migration escape hatch.
- **Idempotent writes**: identical write requests deduplicated within a window (`idempotent_replay`, exit 0) — AI retries can't create duplicates; `ATLASSIAN_CLI_IDEMPOTENCY_WINDOW` / `ATLASSIAN_CLI_FORCE_WRITE`.
- **Audit trail**: every write op (and replay) appended to `audit.jsonl` with `replayed` flag; `atlassian-cli audit` command; disk-protected (rotation + prune, no unbounded growth).
- **Context economy**: `jira search --fields/--start-at`; clap errors as structured JSON; stdout kept machine-pure (human text to stderr); `config path` JSON output.
- **Self-introspection**: `atlassian-cli schema [path...]` renders the clap command tree as JSON with `write: true` markers.
- **JQL & input guards**: local JQL syntax validation; `time_spent` unit validation; `--started` range validation; `[~mention]` syntax validation; `jira suggest-fields` / `jira suggest-values` (autocompletedata API); `ensure_clean_id` for resource IDs.
- **Custom fields**: `--custom KEY=VAL` and `--custom-json` on create/update; `jira fields` introspection.
- `jira attachment-download` (PAT-authenticated, ID or filename); Confluence search pagination; Bitbucket `diff-pr --stat/--file/--max-lines/--offset`.
- `Cargo.lock` committed for reproducible builds.

### Fixed

- `install.sh` now verifies SHA256 checksums against `checksums.txt` before installing release assets (supply-chain tamper protection; graceful degradation for old releases).

## [0.2.4] - 2026-08-14

Initial published release (install.sh + Homebrew tap + embedded agent Skill). Historical details not recorded; see git history.
