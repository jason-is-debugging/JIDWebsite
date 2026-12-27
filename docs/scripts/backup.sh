#!/usr/bin/env bash
# 阶段四 O-06：备份与恢复。
#
# 备份内容：SQLite 数据库一致性快照 + 网盘目录打包。
# 用法：
#   docs/scripts/backup.sh                  # 创建备份
#   docs/scripts/backup.sh --restore <dir>  # 从指定备份目录恢复
#
# 环境变量：DATABASE_URL（必填）、STORAGE_DIR（必填）、BACKUP_DIR（默认 /opt/jid/backups）。

set -euo pipefail

BACKUP_DIR="${BACKUP_DIR:-/opt/jid/backups}"

usage() {
    echo "用法: $0 [--restore <备份目录>]" >&2
    exit 1
}

db_path_from_url() {
    local url="${DATABASE_URL:?必须设置 DATABASE_URL}"
    case "$url" in
        sqlite:///*) echo "${url#sqlite://}" ;;
        sqlite://*)  echo "/${url#sqlite://}" ;;
        sqlite:*)    echo "${url#sqlite:}" ;;
        *)           echo "不支持的 DATABASE_URL: $url" >&2; return 1 ;;
    esac
}

do_backup() {
    local db_path
    db_path="$(db_path_from_url)"
    [[ -f "$db_path" ]] || { echo "数据库文件不存在: $db_path" >&2; exit 1; }
    [[ -d "${STORAGE_DIR:?必须设置 STORAGE_DIR}" ]] || { echo "存储目录不存在: $STORAGE_DIR" >&2; exit 1; }
    command -v sqlite3 >/dev/null || { echo "需要 sqlite3 命令做一致性备份" >&2; exit 1; }

    local stamp
    stamp="$(date -u +%Y%m%dT%H%M%SZ)"
    local target="$BACKUP_DIR/$stamp"
    mkdir -p "$target"

    # SQLite 在线备份 API —— 比直接 cp 数据库文件安全（WAL 模式下不会漏事务）。
    sqlite3 "$db_path" ".backup '$target/jid.db'"
    tar -czf "$target/drive.tar.gz" -C "$STORAGE_DIR" drive
    sha256sum "$target/jid.db" "$target/drive.tar.gz" > "$target/SHA256SUMS"

    echo "备份完成: $target"
}

do_restore() {
    local source="$1"
    local db_path
    db_path="$(db_path_from_url)"
    [[ -f "$source/jid.db" && -f "$source/drive.tar.gz" ]] || {
        echo "备份目录不完整: $source" >&2; exit 1;
    }
    (cd "$source" && sha256sum -c SHA256SUMS)

    mkdir -p "$(dirname "$db_path")" "$STORAGE_DIR"
    # 恢复前保留现场，避免误恢复无法回退。
    if [[ -f "$db_path" ]]; then
        cp -a "$db_path" "$db_path.pre-restore"
    fi
    cp "$source/jid.db" "$db_path"
    tar -xzf "$source/drive.tar.gz" -C "$STORAGE_DIR"
    echo "恢复完成。请确认服务已停止后再操作，必要时用 $db_path.pre-restore 回退。"
}

case "${1:-}" in
    "") do_backup ;;
    --restore)
        [[ $# -eq 2 ]] || usage
        do_restore "$2"
        ;;
    *) usage ;;
esac
