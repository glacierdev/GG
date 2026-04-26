#!/bin/bash
set -e

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
source "${SCRIPT_DIR}/common/test_utils.sh"
source "${SCRIPT_DIR}/common/git_utils.sh"
source "${SCRIPT_DIR}/common/api_utils.sh"

start_test "07_backup_restore_test"

log_info "Testing backup and restore functionality"

log_info "Checking backup database connectivity"
if PGPASSWORD=gg_password_secure_2024 psql -h gg-database -U gg_user -d gg_backup -c "SELECT 1" > /dev/null 2>&1; then
    log_success "Backup database is accessible"
else
    log_error "Cannot connect to backup database"
    end_test 30
fi

log_info "Verifying database schema"
TABLES=$(PGPASSWORD=gg_password_secure_2024 psql -h gg-database -U gg_user -d gg_backup -t -c "\dt" | grep -c "repositories\|filtered_repos\|commits\|backup_metadata" || true)
if [ "$TABLES" -ge 4 ]; then
    log_success "Database schema is correct (found $TABLES tables)"
else
    log_error "Database schema is incomplete (found $TABLES tables, expected 4)"
    end_test 30
fi

log_info "Switching to role2 (filtered repo already exists from previous tests)"
curl -s -X POST http://git-server:3031/user/update-role \
    -H "Content-Type: application/json" \
    -d "{\"ssh_key\": \"$(cat /root/.ssh/id_rsa.pub)\", \"new_role\": \"role2\"}" > /dev/null 2>&1

log_success "Switched to role2 - will backup existing filtered repository"

log_info "Triggering manual backup of existing filtered repo via API"
BACKUP_RESPONSE=$(curl -s -X POST http://git-server:3031/backup/trigger \
    -H "Content-Type: application/json" \
    -d '{
        "repo_path": "/srv/git/repo.git",
        "role": "role2"
    }')

BACKUP_SUCCESS=$(echo "$BACKUP_RESPONSE" | jq -r '.success')
COMMITS_BACKED_UP=$(echo "$BACKUP_RESPONSE" | jq -r '.commits_backed_up')

if [ "$BACKUP_SUCCESS" = "true" ]; then
    log_success "Backup successful: $COMMITS_BACKED_UP commits backed up"
else
    BACKUP_MESSAGE=$(echo "$BACKUP_RESPONSE" | jq -r '.message')
    log_error "Backup failed: $BACKUP_MESSAGE"
    end_test 31
fi

log_info "Verifying backup in database"
DB_BACKUP_CHECK=$(PGPASSWORD=gg_password_secure_2024 psql -h gg-database -U gg_user -d gg_backup -t -c "
SELECT COUNT(*) FROM filtered_repos fr
JOIN repositories r ON fr.repository_id = r.id
WHERE r.original_path = '/srv/git/repo.git' AND fr.role = 'role2'
" | tr -d ' ')

if [ "$DB_BACKUP_CHECK" -eq 1 ]; then
    log_success "Backup verified in database"
else
    log_error "Backup not found in database"
    end_test 31
fi

log_info "Verifying backed up commits count"
DB_COMMITS_COUNT=$(PGPASSWORD=gg_password_secure_2024 psql -h gg-database -U gg_user -d gg_backup -t -c "
SELECT COUNT(*) FROM commits c
JOIN filtered_repos fr ON c.filtered_repo_id = fr.id
JOIN repositories r ON fr.repository_id = r.id
WHERE r.original_path = '/srv/git/repo.git' AND fr.role = 'role2'
" | tr -d ' ')

if [ "$DB_COMMITS_COUNT" -eq "$COMMITS_BACKED_UP" ]; then
    log_success "Commit count matches: $DB_COMMITS_COUNT commits in database"
else
    log_error "Commit count mismatch: DB has $DB_COMMITS_COUNT, expected $COMMITS_BACKED_UP"
    end_test 31
fi

log_info "Deleting filtered repository from disk via test API"

DELETE_RESPONSE=$(curl -s -X POST http://git-server:3031/test/delete-filtered \
    -H "Content-Type: application/json" \
    -d '{
        "repo_path": "/srv/git/repo.git",
        "role": "role2"
    }')

DELETE_SUCCESS=$(echo "$DELETE_RESPONSE" | jq -r '.success')

if [ "$DELETE_SUCCESS" = "true" ]; then
    log_success "Filtered repository deleted from disk"
else
    DELETE_MESSAGE=$(echo "$DELETE_RESPONSE" | jq -r '.message')
    log_error "Failed to delete filtered repository: $DELETE_MESSAGE"
    end_test 31
fi

sleep 1

log_info "Verifying backup persists in database after disk cleanup"
DB_BACKUP_CHECK_AFTER=$(PGPASSWORD=gg_password_secure_2024 psql -h gg-database -U gg_user -d gg_backup -t -c "
SELECT COUNT(*) FROM filtered_repos fr
JOIN repositories r ON fr.repository_id = r.id
WHERE r.original_path = '/srv/git/repo.git' AND fr.role = 'role2'
" | tr -d ' ')

if [ "$DB_BACKUP_CHECK_AFTER" -eq 1 ]; then
    log_success "Backup persists in database after disk cleanup"
else
    log_error "Backup lost from database"
    end_test 31
fi

log_info "Testing restoration: Cloning after filtered repo was deleted from disk"
ssh-keygen -R git-server 2>/dev/null || true

GIT_SSH_COMMAND="ssh -o StrictHostKeyChecking=no -i /root/.ssh/id_rsa" \
    git clone git@git-server:/srv/git/repo.git cloned-repo-restore-test > /dev/null 2>&1

if [ -d "cloned-repo-restore-test" ]; then
    log_success "Repository cloned successfully - restoration worked"
else
    log_error "Failed to clone repository after cleanup - restoration failed"
    end_test 32
fi

log_info "Verifying restored repository has correct content"
cd cloned-repo-restore-test

if [ -f "multi_test_1" ] && [ -f "multi_test_2" ]; then
    log_success "Restored repository has expected files"
else
    log_error "Restored repository missing expected files"
    end_test 32
fi

if [ ! -f "image2.png" ]; then
    log_success "Filtered files correctly excluded after restoration"
else
    log_error "Filtered files present after restoration (filtering not applied)"
    end_test 32
fi

cd ..
rm -rf cloned-repo-restore-test

log_info "Checking backup operation logs"
BACKUP_LOGS=$(PGPASSWORD=gg_password_secure_2024 psql -h gg-database -U gg_user -d gg_backup -t -c "
SELECT COUNT(*) FROM backup_metadata
WHERE repository_path = '/srv/git/repo.git'
  AND role = 'role2'
  AND operation_type IN ('backup', 'restore')
  AND status = 'completed'
" | tr -d ' ')

if [ "$BACKUP_LOGS" -ge 1 ]; then
    log_success "Found $BACKUP_LOGS backup operations in logs"
else
    log_info "Backup metadata may not be fully logged yet (async operation)"
fi

log_info "Backup/restore test complete"
log_success "All backup and restore tests passed"

end_test 0
