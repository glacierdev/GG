use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Repository {
    pub description: Option<String>,
    pub roles: HashMap<String, RoleConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoleConfig {
    pub exclude_files: Vec<String>,
    pub exclude_patterns: Vec<String>,
    #[serde(default)]
    pub exclude_paths: Vec<String>,
    #[serde(default)]
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RepoStorage {
    pub repos: HashMap<String, OriginalRepoInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OriginalRepoInfo {
    pub commits: Vec<String>,
    pub filtered_repos_info: HashMap<String, FilteredRepoInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FilteredRepoInfo {
    pub repo_path: String,
    pub need_update: bool,
    pub commits: Vec<String>,
}

#[derive(Debug, Clone)]
pub enum FilterStatus {
    NoFilteringNeeded,
    Cached(String),
    FilteringRequired,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct FilterRequest {
    pub auth: String,
    pub repo_path: String,
}

#[derive(Debug, Serialize)]
pub struct FilterResponse {
    pub status: String,
    pub message: String,
    pub filtered_path: Option<String>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct RepoInitRequest {
    pub repo_path: String,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct RepoInitResponse {
    pub status: String,
    pub message: String,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct FilteredReposResponse {
    pub repositories: Vec<RepositoryInfo>,
    pub stats: RepositoryStats,
}

#[derive(Debug, Deserialize)]
pub struct PushAuthRequest {
    pub auth: String,
    pub repo_path: String,
    pub ref_from: Option<String>,
    pub ref_to: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct PushAuthResponse {
    pub authorized: bool,
    pub message: String,
    pub role: Option<String>,
    pub excluded_files: Option<Vec<String>>,
    pub violating_commits: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RepositoryInfo {
    pub id: String,
    pub original_path: String,
    pub cached_roles: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RepositoryStats {
    pub total_repositories: usize,
    pub role1_cached: usize,
    pub role2_cached: usize,
}
