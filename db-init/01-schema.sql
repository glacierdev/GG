CREATE EXTENSION IF NOT EXISTS "uuid-ossp";

CREATE TABLE repositories (
    id SERIAL PRIMARY KEY,
    original_path VARCHAR(512) NOT NULL UNIQUE,
    created_at TIMESTAMP NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMP NOT NULL DEFAULT NOW()
);

CREATE TABLE filtered_repos (
    id SERIAL PRIMARY KEY,
    repository_id INTEGER NOT NULL REFERENCES repositories(id) ON DELETE CASCADE,
    role VARCHAR(128) NOT NULL,
    repo_path VARCHAR(512) NOT NULL,
    need_update BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMP NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMP NOT NULL DEFAULT NOW(),
    last_backup_at TIMESTAMP,
    UNIQUE(repository_id, role)
);

CREATE TABLE commits (
    id SERIAL PRIMARY KEY,
    filtered_repo_id INTEGER NOT NULL REFERENCES filtered_repos(id) ON DELETE CASCADE,
    commit_hash VARCHAR(40) NOT NULL,
    commit_order INTEGER NOT NULL,
    commit_message TEXT,
    author_name VARCHAR(256),
    author_email VARCHAR(256),
    created_at TIMESTAMP NOT NULL DEFAULT NOW(),
    UNIQUE(filtered_repo_id, commit_hash)
);

CREATE INDEX idx_commits_filtered_repo_order ON commits(filtered_repo_id, commit_order);
CREATE INDEX idx_commits_hash ON commits(commit_hash);
CREATE INDEX idx_filtered_repos_repo_role ON filtered_repos(repository_id, role);
CREATE INDEX idx_filtered_repos_last_backup ON filtered_repos(last_backup_at);

CREATE TABLE backup_metadata (
    id SERIAL PRIMARY KEY,
    operation_type VARCHAR(32) NOT NULL,
    repository_path VARCHAR(512) NOT NULL,
    role VARCHAR(128),
    status VARCHAR(32) NOT NULL,
    message TEXT,
    created_at TIMESTAMP NOT NULL DEFAULT NOW(),
    completed_at TIMESTAMP
);

CREATE INDEX idx_backup_metadata_timestamp ON backup_metadata(created_at DESC);

GRANT ALL PRIVILEGES ON ALL TABLES IN SCHEMA public TO gg_user;
GRANT ALL PRIVILEGES ON ALL SEQUENCES IN SCHEMA public TO gg_user;

INSERT INTO backup_metadata (operation_type, repository_path, status, message)
VALUES ('system', 'initialization', 'completed', 'Database schema initialized');
