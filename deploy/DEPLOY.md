# Deploy lên server

Chạy bằng Docker (x64 hoặc arm64). Server cần: Docker + Compose plugin, git, ~2 GB RAM trống, và vài GB đĩa cho
`resource-cache` (art tải dần từ CDN, tối đa ~1 GB).

Chỉ **port 16200** cần mở ra internet. Admin (16201) và MariaDB (16207) chỉ bind `127.0.0.1` — truy cập bằng SSH tunnel.

## 0. Server đang chạy (kiểm tra qua SSH ngày 2026-12-02)

- VPS OVH Singapore `51.79.144.168` (`vps-03ac47d5`), user `root`, 15 GB RAM, đĩa 154 GB (đang dùng 69%). Truy cập bằng
  Bitvise profile `500kuser-worker-2`; máy này còn chạy các stack khác (colab-gen, minio, redis, mongodb, pgadmin, nginx
  cho phpMyAdmin) nên tránh trùng port.
- Code ở `/opt/ddtank41` (clone của `phatnguyenmeai/DDTank41-Linux`, nhánh `main`, đang ở commit `015d15f`),
  compose ở `/opt/ddtank41/deploy/docker`. Containers: `ddtank-game-1`, `ddtank-mariadb-1`.
- `DDTANK_PUBLIC_URL=http://51.79.144.168:16200` (HTTP thuần, chưa có domain/HTTPS). `resource-cache` mới ~128 MB.
- Backup tự động đã cài ngày 2026-12-02 (xem mục 4). Các file `.sql` trong `/root` là của project khác.
- **Cảnh báo bảo mật:** `.env` đặt `DDTANK_ADMIN_BIND=0.0.0.0` nên admin (16201, HTTP, chỉ có mật khẩu) đang lộ ra internet.
  Docker publish port bỏ qua `ufw`, nên việc `ufw` không liệt kê 16200/16201 không có nghĩa là chúng bị chặn. Nên xoá dòng đó
  và dùng SSH tunnel (mục 2).

## 1. Cài mới

```bash
git clone <repo-url> ddtank && cd ddtank/deploy/docker
./init-env.sh http://<IP-hoặc-domain>:16200   # ghi .env với mật khẩu ngẫu nhiên
docker compose up -d --build
docker compose logs -f game                   # chờ "All services are running"
```

- `DDTANK_PUBLIC_URL` trong `.env` phải đúng địa chỉ người chơi mở (không có `/` cuối). Có domain + HTTPS: dùng
  `https://domain` và cấu hình nginx như mục "Behind nginx" trong `README.md` (cần cả `location /socket/` với Upgrade).
- Lần đầu MariaDB tạo DB từ `Database/mariadb/*.sql`. Nếu `deploy/docker/seed/ddtank.sql` tồn tại thì nạp file đó thay
  (xem mục 4 để chuyển dữ liệu từ máy dev).
- Mật khẩu admin: `DDTANK_ADMIN_PASSWORD` trong `.env`. **Mật khẩu DB chỉ đọc khi tạo DB lần đầu** — đổi sau đó không có tác dụng.

## 2. Truy cập admin

```bash
ssh -L 16201:127.0.0.1:16201 <user>@<server>   # rồi mở http://127.0.0.1:16201
```

## 3. Cập nhật phiên bản mới

```bash
cd ddtank && git pull
cd deploy/docker && docker compose up -d --build
```

- Container `game` được stop có grace 60s để server lưu người chơi/guild — **đừng `kill`/`down -t 0`**.
- `mariadb-data` là named volume nên dữ liệu giữ nguyên qua rebuild.
- **Thay đổi SQL** (`Database/mariadb/*.sql`, `manual/`, `fixes.sql`) KHÔNG tự áp dụng lên DB đã có (script initdb chỉ
  chạy khi volume rỗng). Áp tay, ví dụ:
  ```bash
  docker compose exec -T mariadb sh -c 'MYSQL_PWD="$MARIADB_ROOT_PASSWORD" mariadb -uroot -P16207 Project_Player34' < ../../Database/mariadb/fixes.sql
  ```
  (đổi tên DB cho đúng; stored procedure mới/sửa thì chạy lại đúng đoạn `CREATE PROCEDURE` đó.)
- Thay đổi `Tank.Request/*.xml`, `Tank.Flash`, client `2.png`: đều được COPY vào image nên cần `--build`; trình duyệt tự lấy
  `2.png` mới khi reload.
- Thêm biến môi trường mới vào `.env` → `docker compose up -d` (không cần build).

## 4. Backup / chuyển dữ liệu

Backup (từ `deploy/docker`):

```bash
docker compose exec mariadb sh -c 'MYSQL_PWD="$MARIADB_ROOT_PASSWORD" mariadb-dump -uroot -P16207 --routines \
  --databases Project_Player34 Project_Game34 Db_Membership' > backup-$(date +%F).sql
```

Tự động: `deploy/docker/backup.sh` (cài trên server thành `/usr/local/bin/ddtank-backup`, cron `/etc/cron.d/ddtank-backup`
chạy 04:00 mỗi ngày). Ghi `/var/backups/ddtank/ddtank-*.sql.gz`, giữ 7 ngày, log `/var/log/ddtank-backup.log`.
Cập nhật script thì copy lại file lên server. Backup vẫn nằm cùng ổ đĩa với server — nên định kỳ copy ra ngoài. `data/resource-cache/` là cache, mất thì tự tải lại.

Chuyển DB từ máy dev lên server mới: chạy `./export-db.sh` ở máy dev (ghi `seed/ddtank.sql`), copy thư mục
`deploy/docker` (kèm `seed/`) lên server, rồi cài mới — **trước lần start đầu tiên**.

Restore vào server đang chạy: `docker compose exec -T mariadb sh -c 'MYSQL_PWD="$MARIADB_ROOT_PASSWORD" mariadb -uroot -P16207' < backup.sql`.

## 5. Vận hành

| Việc | Lệnh (trong `deploy/docker`) |
|---|---|
| Trạng thái | `docker compose ps` |
| Log game | `docker compose logs -f game` (file log: `data/logs/`) |
| Restart | `docker compose restart game` |
| Dừng (lưu dữ liệu) | `docker compose stop` |
| Xoá hết kể cả DB | `docker compose down -v` — **mất toàn bộ tài khoản/nhân vật** |

Tùy chọn trong `.env`: `DDTANK_AUTOBOT_WAIT_SECONDS` (giây chờ người thật trước khi ghép bot; bỏ trống = mặc định
trong `Fighting.Service/App.config`), `DDTANK_TZ`, `DDTANK_RESOURCE_UPSTREAM`, `DDTANK_RUFFLE_URL`.
Danh sách đầy đủ ở `README.md` → "Settings".

## 6. Rollback

```bash
git checkout <commit-cũ> && cd deploy/docker && docker compose up -d --build
```

Nếu bản mới đã sửa schema/procedure trên DB, rollback code không hoàn tác DB — restore từ backup trước khi cập nhật
(luôn backup trước mục 3).

## Sự cố thường gặp

- Trang trắng / game không kết nối: kiểm tra `DDTANK_PUBLIC_URL` và proxy `/socket/` (WebSocket) nếu đứng sau nginx/Cloudflare.
- `game` restart liên tục: một service con thoát nên `start.sh` dừng cả container — xem `docker compose logs game`.
- Art không hiện: server không ra được `DDTANK_RESOURCE_UPSTREAM`, hoặc copy sẵn `resource-cache` vào `data/`.
