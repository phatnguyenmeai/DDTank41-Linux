#!/usr/bin/env bash
# Daily dump of the 3 game databases -> $BACKUP_DIR/ddtank-YYYY-MM-DD_HHMM.sql.gz, keeps the last $KEEP_DAYS days.
# Install (server): cp backup.sh /usr/local/bin/ddtank-backup && chmod +x /usr/local/bin/ddtank-backup
#   echo '0 4 * * * root /usr/local/bin/ddtank-backup >> /var/log/ddtank-backup.log 2>&1' > /etc/cron.d/ddtank-backup
set -euo pipefail
COMPOSE_DIR="${COMPOSE_DIR:-/opt/ddtank41/deploy/docker}"
BACKUP_DIR="${BACKUP_DIR:-/var/backups/ddtank}"
KEEP_DAYS="${KEEP_DAYS:-7}"
MIN_FREE_MB="${MIN_FREE_MB:-2048}"
mkdir -p "$BACKUP_DIR"; chmod 700 "$BACKUP_DIR"
# never fill the disk: skip when free space is low, and drop a half-written file on any failure
free=$(df -Pm "$BACKUP_DIR" | awk 'NR==2{print $4}')
[ "$free" -ge "$MIN_FREE_MB" ] || { echo "$(date -Is) SKIP: only ${free}MB free (< ${MIN_FREE_MB}MB)" >&2; exit 1; }
out="$BACKUP_DIR/ddtank-$(date +%F_%H%M).sql.gz"
trap 'rm -f "$out.tmp"' EXIT
cd "$COMPOSE_DIR"
docker compose exec -T mariadb sh -c 'MYSQL_PWD="$MARIADB_ROOT_PASSWORD" mariadb-dump -uroot -P16207 --routines --triggers --events --single-transaction --databases Project_Player34 Project_Game34 Db_Membership' \
  | gzip > "$out.tmp"
# a failed dump must not leave a "good-looking" file (pipefail aborts before this mv)
mv "$out.tmp" "$out"
find "$BACKUP_DIR" -name 'ddtank-*.sql.gz' -mtime +"$KEEP_DAYS" -delete
echo "$(date -Is) wrote $out ($(du -h "$out" | cut -f1))"
