# jvmsense3 Serverless Backend

这个 backend 使用 Cloudflare Workers + D1 + R2 + Workers KV，替代原来的 Actix + SQLite 本地服务。

## 关键变化

- Workers 端无法运行 JVM / JNI，因此不再支持服务端直接生成 `runtime report`
- `jvmsense3` 或 GUI 需要把已经生成好的 `report` JSON 上传到 `/api/jvmsense3/runtime-reports`
- 登录与注册接口保持为：
  - `POST /api/auth/register`
  - `POST /api/auth/login`

## 初始化

1. 在仓库根目录安装依赖

```bash
pnpm install
```

2. 创建 D1 数据库

```bash
pnpm --filter jvmsense3-serverless-backend exec wrangler d1 create jvmsense3-db
```

把命令输出里的 `database_id` 填回 [wrangler.jsonc](/mnt/d/Project/jvmsense3/apps/backend/wrangler.jsonc)。

3. 创建 R2 bucket

```bash
pnpm --filter jvmsense3-serverless-backend exec wrangler r2 bucket create jvmsense3-runtime-reports
pnpm --filter jvmsense3-serverless-backend exec wrangler r2 bucket create jvmsense3-java-artifacts
```

其中：

- `jvmsense3-runtime-reports` 用于保存 runtime report JSON
- `jvmsense3-java-artifacts` 用于保存开发者上传的 Jar

4. 创建 Workers KV namespace

```bash
pnpm --filter jvmsense3-serverless-backend exec wrangler kv namespace create jvmsense3-runtime-cache
```

5. 配置本地密钥

```bash
cp apps/backend/.dev.vars.example apps/backend/.dev.vars
```

6. 应用本地 migration

```bash
pnpm migrate:local
```

## 本地开发

```bash
pnpm dev:backend
```

## 部署

先设置生产 JWT secret：

```bash
pnpm --filter jvmsense3-serverless-backend exec wrangler secret put JWT_SECRET
```

然后应用远端 migration 并部署：

```bash
pnpm migrate:remote
pnpm deploy:backend
```

`runtime report` 的完整 JSON 会写入 R2，D1 里保留索引和兼容副本，详情读取优先走 R2。
Workers KV 作为缓存层，缓存 `runtime-reports` 列表和详情响应，默认 TTL 为 300 秒。
缓存 key 带版本信息，避免更新后读到旧值；旧 key 会在 TTL 到期后自然淘汰。

开发者上传的 Jar 会以原始文件的 `SHA-256` 为主键做去重，R2 只保存 `zstd` 压缩后的对象：

- 客户端会先把所有文件的原始 `SHA-256` 和大小发到 `resolve` 接口预检
- Worker 如果已经存在相同内容，会直接把 artifact 绑定给当前开发者，客户端不再重复压缩和上传
- 只有服务端判定缺失的文件，客户端才会继续做 `zstd` 压缩并上传
- Worker 流式验证 `x-artifact-sha256`、`x-artifact-size`
- Worker 流式验证 `x-artifact-compressed-sha256`、`x-artifact-compressed-size`
- 检查压缩体的 `zstd` frame 魔数
- 只要 hash 相同，就不会在 R2 里再保存第二份 blob

## 接口

- `GET /health`
- `POST /api/auth/register`
- `POST /api/auth/login`
- `GET /api/developer/java-artifacts`
- `GET /api/developer/java-artifacts/:id`
- `POST /api/developer/java-artifacts/resolve`
- `POST /api/developer/java-artifacts/upload`
- `GET /api/developer/java-applications`
- `GET /api/developer/java-applications/:id`
- `POST /api/developer/java-applications`
- `GET /api/jvmsense3/runtime-reports`
- `GET /api/jvmsense3/runtime-reports/:id`
- `POST /api/jvmsense3/runtime-reports`
- `PUT /api/jvmsense3/runtime-reports/:id`
- `DELETE /api/jvmsense3/runtime-reports/:id`

## 预检 Jar 示例

```json
{
  "artifacts": [
    {
      "file_name": "app.jar",
      "sha256": "<raw sha256>",
      "size_bytes": 123456,
      "artifact_kind": "java-archive"
    }
  ]
}
```

如果返回条目里的 `upload_required` 是 `false`，说明服务端已经有这份内容，客户端可以直接复用返回的 `artifact.id`。

## 上传 Jar 示例

```bash
sha256=$(sha256sum ./app.jar | awk '{print $1}')
size=$(stat -c%s ./app.jar)
zstd -q -19 -o ./app.jar.zst ./app.jar
compressed_sha256=$(sha256sum ./app.jar.zst | awk '{print $1}')
compressed_size=$(stat -c%s ./app.jar.zst)

curl -X POST https://api.huzuni.dev/api/developer/java-artifacts/upload \
  -H "Authorization: Bearer <token>" \
  -H "Content-Type: application/java-archive" \
  -H "Content-Encoding: zstd" \
  -H "x-artifact-kind: java-archive" \
  -H "x-artifact-filename: app.jar" \
  -H "x-artifact-sha256: ${sha256}" \
  -H "x-artifact-size: ${size}" \
  -H "x-artifact-compressed-sha256: ${compressed_sha256}" \
  -H "x-artifact-compressed-size: ${compressed_size}" \
  --data-binary @./app.jar.zst
```

## 创建 Java 应用示例

```json
{
  "name": "Example Protected App",
  "main_class": "example.Main",
  "entry_artifact_id": 1,
  "classpath_artifact_ids": [2, 3],
  "native_artifact_ids": [4, 5]
}
```

`native_artifact_ids` 应上传真正的 native 库文件，例如 `.dll`、`.so`、`.dylib`，不要再把它们打成 Jar。

## 上传 runtime report 示例

```json
{
  "name": "local-jvm-snapshot",
  "notes": "uploaded from desktop client",
  "report": {
    "jvm_path": "D:\\Project\\jvmsense3\\jdk-21.0.10+7-jre\\bin\\server\\jvm.dll",
    "jni_version": "V8",
    "generated_classes": [],
    "secure_classes": {
      "class_loader_name": "example.Loader",
      "stream_handler_name": "example.Handler",
      "url_connection_name": "example.Connection",
      "native_check_results": []
    }
  }
}
```
