interface Env {
  DB: D1Database;
  REPORTS_BUCKET: R2Bucket;
  JAVA_ARTIFACTS_BUCKET: R2Bucket;
  REPORTS_CACHE: KVNamespace;
  JWT_SECRET: string;
  JWT_ISSUER?: string;
  JWT_TTL_SECONDS?: string;
}

type D1Value = null | number | string;

interface D1PreparedStatement {
  bind(...values: D1Value[]): D1PreparedStatement;
  all<T = unknown>(): Promise<{ results: T[] }>;
  first<T = unknown>(): Promise<T | null>;
  run(): Promise<{ meta?: { changes?: number; last_row_id?: number } }>;
}

interface D1Database {
  prepare(query: string): D1PreparedStatement;
}

interface R2PutOptions {
  sha256?: string;
  httpMetadata?: {
    contentType?: string;
    contentEncoding?: string;
  };
  customMetadata?: Record<string, string>;
}

interface R2ObjectBody {
  body: ReadableStream<unknown> | null;
  text(): Promise<string>;
  arrayBuffer(): Promise<ArrayBuffer>;
}

interface R2StoredObject {
  key: string;
  size: number;
}

interface R2Bucket {
  put(
    key: string,
    value: string | ReadableStream<unknown>,
    options?: R2PutOptions,
  ): Promise<R2StoredObject>;
  get(key: string): Promise<R2ObjectBody | null>;
  delete(key: string): Promise<void>;
}

interface KVGetOptions {
  type?: "text";
}

interface KVPutOptions {
  expirationTtl?: number;
}

interface KVNamespace {
  get(key: string, options?: KVGetOptions): Promise<string | null>;
  put(key: string, value: string, options?: KVPutOptions): Promise<void>;
  delete(key: string): Promise<void>;
}

interface UserRow {
  id: number;
  username: string;
  email: string;
  password_hash: string;
  created_at: number;
  updated_at: number;
}

interface RuntimeReportSnapshotRow {
  id: number;
  user_id: number;
  name: string;
  notes: string | null;
  report_json: string;
  report_r2_key: string | null;
  created_at: number;
  updated_at: number;
}

interface RuntimeReportListVersionRow {
  total: number;
  max_updated_at: number | null;
}

interface JavaArtifactRow {
  id: number;
  sha256_hex: string;
  size_bytes: number;
  content_type: string;
  artifact_kind: DeveloperArtifactKind;
  r2_key: string;
  storage_encoding: JavaArtifactStorageEncoding;
  stored_size_bytes: number;
  created_by_user_id: number;
  created_at: number;
  updated_at: number;
}

interface JavaUserArtifactRow extends JavaArtifactRow {
  file_name: string;
  linked_created_at: number;
  linked_updated_at: number;
}

interface JavaApplicationRow {
  id: number;
  owner_user_id: number;
  name: string;
  main_class: string;
  entry_artifact_id: number;
  entry_file_name: string;
  created_at: number;
  updated_at: number;
}

interface JavaApplicationSummaryRow extends JavaApplicationRow {
  entry_sha256_hex: string;
  entry_size_bytes: number;
  entry_content_type: string;
  classpath_count: number;
  native_count: number;
}

interface JavaClasspathArtifactRow {
  application_id: number;
  artifact_id: number;
  file_name: string;
  position: number;
  sha256_hex: string;
  size_bytes: number;
  content_type: string;
}

interface JavaNativeArtifactRow {
  application_id: number;
  artifact_id: number;
  file_name: string;
  position: number;
  sha256_hex: string;
  size_bytes: number;
  content_type: string;
}

interface JwtClaims {
  sub: string;
  username: string;
  email: string;
  iss: string;
  iat: number;
  exp: number;
}

class HttpError extends Error {
  constructor(
    public readonly status: number,
    public readonly code: string,
    message: string,
  ) {
    super(message);
  }
}

const corsHeaders = {
  "access-control-allow-origin": "*",
  "access-control-allow-headers":
    "authorization, content-type, content-encoding, x-artifact-kind, x-artifact-filename, x-artifact-sha256, x-artifact-size, x-artifact-compressed-sha256, x-artifact-compressed-size",
  "access-control-allow-methods": "GET,POST,PUT,DELETE,OPTIONS",
} as const;

export default {
  async fetch(request: Request, env: Env): Promise<Response> {
    if (request.method === "OPTIONS") {
      return new Response(null, {
        status: 204,
        headers: corsHeaders,
      });
    }

    const url = new URL(request.url);
    const path = normalizePath(url.pathname);

    try {
      if (path === "/health" && request.method === "GET") {
        return jsonResponse({
          status: "ok",
          service: "jvmsense3-serverless-backend",
          timestamp: currentUnixTimestamp(),
        });
      }

      if (path === "/api/auth/register" && request.method === "POST") {
        return await registerUser(request, env);
      }

      if (path === "/api/auth/login" && request.method === "POST") {
        return await loginUser(request, env);
      }

      if (path === "/api/developer/java-artifacts" && request.method === "GET") {
        return await listJavaArtifacts(request, env);
      }

      if (path === "/api/developer/java-artifacts/resolve" && request.method === "POST") {
        return await resolveJavaArtifacts(request, env);
      }

      if (path === "/api/developer/java-artifacts/upload" && request.method === "POST") {
        return await uploadJavaArtifact(request, env);
      }

      if (path === "/api/developer/java-applications" && request.method === "GET") {
        return await listJavaApplications(request, env);
      }

      if (path === "/api/developer/java-applications" && request.method === "POST") {
        return await createJavaApplication(request, env);
      }

      if (path === "/api/jvmsense3/runtime-report" && request.method === "GET") {
        throw new HttpError(
          501,
          "workers_runtime_report_not_supported",
          "Cloudflare Workers cannot generate JVM runtime reports. Upload reports from jvmsense3 instead.",
        );
      }

      if (path === "/api/jvmsense3/runtime-reports" && request.method === "GET") {
        return await listRuntimeReports(request, env);
      }

      if (path === "/api/jvmsense3/runtime-reports" && request.method === "POST") {
        return await createRuntimeReport(request, env);
      }

      const runtimeReportId = matchPathId(path, "/api/jvmsense3/runtime-reports/");
      if (runtimeReportId !== null && request.method === "GET") {
        return await getRuntimeReport(request, env, runtimeReportId);
      }

      if (runtimeReportId !== null && request.method === "PUT") {
        return await updateRuntimeReport(request, env, runtimeReportId);
      }

      if (runtimeReportId !== null && request.method === "DELETE") {
        return await deleteRuntimeReport(request, env, runtimeReportId);
      }

      const javaArtifactId = matchPathId(path, "/api/developer/java-artifacts/");
      const javaArtifactDownloadId = matchPathIdWithSuffix(
        path,
        "/api/developer/java-artifacts/",
        "/download",
      );
      if (javaArtifactDownloadId !== null && request.method === "GET") {
        return await downloadJavaArtifact(request, env, javaArtifactDownloadId);
      }

      if (javaArtifactId !== null && request.method === "GET") {
        return await getJavaArtifact(request, env, javaArtifactId);
      }

      const javaApplicationId = matchPathId(path, "/api/developer/java-applications/");
      if (javaApplicationId !== null && request.method === "GET") {
        return await getJavaApplication(request, env, javaApplicationId);
      }

      throw new HttpError(404, "not_found", `route ${request.method} ${path} not found`);
    } catch (error) {
      return handleError(error);
    }
  },
};

async function registerUser(request: Request, env: Env): Promise<Response> {
  assertJwtSecretConfigured(env);
  const payload = await parseJson(request);
  const username = validateUsername(asString(payload.username, "username"));
  const email = validateEmail(asString(payload.email, "email"));
  const password = validatePassword(asString(payload.password, "password"));

  const existing = await env.DB.prepare(
    "SELECT id, username, email, password_hash, created_at, updated_at FROM users WHERE username = ? OR email = ? LIMIT 1",
  )
    .bind(username, email)
    .first<UserRow>();

  if (existing) {
    if (existing.username === username) {
      throw new HttpError(409, "username_exists", "username already exists");
    }
    throw new HttpError(409, "email_exists", "email already exists");
  }

  const now = currentUnixTimestamp();
  const passwordHash = await hashPassword(password);
  const result = await env.DB.prepare(
    "INSERT INTO users (username, email, password_hash, created_at, updated_at) VALUES (?, ?, ?, ?, ?)",
  )
    .bind(username, email, passwordHash, now, now)
    .run();

  const userId = getLastInsertId(result, "user");
  const user = await getUserById(env, userId);

  return jsonResponse(await buildAuthResponse(env, user), 201);
}

async function loginUser(request: Request, env: Env): Promise<Response> {
  assertJwtSecretConfigured(env);
  const payload = await parseJson(request);
  const identifier = asString(payload.identifier, "identifier").trim();
  const password = asString(payload.password, "password");

  if (!identifier) {
    throw new HttpError(400, "invalid_identifier", "identifier must not be empty");
  }

  const lookupEmail = identifier.toLowerCase();
  const user = await env.DB.prepare(
    "SELECT id, username, email, password_hash, created_at, updated_at FROM users WHERE username = ? OR email = ? LIMIT 1",
  )
    .bind(identifier, lookupEmail)
    .first<UserRow>();

  if (!user || !(await verifyPassword(password, user.password_hash))) {
    throw new HttpError(401, "invalid_credentials", "invalid username/email or password");
  }

  return jsonResponse(await buildAuthResponse(env, user));
}

async function listJavaArtifacts(request: Request, env: Env): Promise<Response> {
  const claims = await authenticateRequest(request, env);
  const userId = Number(claims.sub);
  const { results } = await env.DB.prepare(
    `SELECT
      a.id,
      a.sha256_hex,
      a.size_bytes,
      a.content_type,
      a.artifact_kind,
      a.r2_key,
      a.storage_encoding,
      a.stored_size_bytes,
      a.created_by_user_id,
      a.created_at,
      a.updated_at,
      ua.file_name,
      ua.created_at AS linked_created_at,
      ua.updated_at AS linked_updated_at
    FROM java_user_artifacts ua
    INNER JOIN java_artifacts a ON a.id = ua.artifact_id
    WHERE ua.user_id = ?
    ORDER BY ua.updated_at DESC, a.id DESC`,
  )
    .bind(userId)
    .all<JavaUserArtifactRow>();

  return jsonResponse(results.map((row) => javaUserArtifactResponse(row)));
}

async function getJavaArtifact(
  request: Request,
  env: Env,
  artifactId: number,
): Promise<Response> {
  const claims = await authenticateRequest(request, env);
  const userArtifact = await getUserVisibleJavaArtifactById(
    env,
    Number(claims.sub),
    artifactId,
  );
  return jsonResponse(javaUserArtifactResponse(userArtifact));
}

async function downloadJavaArtifact(
  request: Request,
  env: Env,
  artifactId: number,
): Promise<Response> {
  const claims = await authenticateRequest(request, env);
  const userArtifact = await getUserVisibleJavaArtifactById(
    env,
    Number(claims.sub),
    artifactId,
  );
  const object = await env.JAVA_ARTIFACTS_BUCKET.get(userArtifact.r2_key);

  if (!object || !object.body) {
    throw new HttpError(
      404,
      "java_artifact_content_not_found",
      `artifact content ${artifactId} is missing from object storage`,
    );
  }

  const headers = new Headers(corsHeaders);
  headers.set("cache-control", "no-store");
  headers.set("content-type", userArtifact.content_type);
  headers.set("content-length", String(userArtifact.stored_size_bytes));
  headers.set("x-artifact-id", String(userArtifact.id));
  headers.set("x-artifact-kind", userArtifact.artifact_kind);
  headers.set("x-artifact-sha256", userArtifact.sha256_hex);
  headers.set("x-artifact-size", String(userArtifact.size_bytes));
  headers.set("x-artifact-storage-encoding", userArtifact.storage_encoding);
  headers.set("x-artifact-stored-size", String(userArtifact.stored_size_bytes));

  if (userArtifact.storage_encoding !== "identity") {
    headers.set("content-encoding", userArtifact.storage_encoding);
  }

  return new Response(object.body, {
    status: 200,
    headers,
  });
}

async function resolveJavaArtifacts(request: Request, env: Env): Promise<Response> {
  const claims = await authenticateRequest(request, env);
  const userId = Number(claims.sub);
  const payload = await parseJson(request);
  const artifacts = validateJavaArtifactResolvePayload(payload);
  const resolvedArtifacts: Array<{
    request: JavaArtifactResolveRequestItem;
    existingArtifact: JavaArtifactRow | null;
  }> = [];

  for (const artifact of artifacts) {
    const existingArtifact = await getJavaArtifactBySha256(env, artifact.sha256Hex);
    if (existingArtifact && existingArtifact.artifact_kind !== artifact.artifactKind) {
      throw new HttpError(
        409,
        "artifact_kind_conflict",
        `artifact ${existingArtifact.id} already exists as ${existingArtifact.artifact_kind}`,
      );
    }

    if (existingArtifact && existingArtifact.size_bytes !== artifact.sizeBytes) {
      throw new HttpError(
        409,
        "artifact_size_conflict",
        `artifact ${existingArtifact.id} already exists with size ${existingArtifact.size_bytes}`,
      );
    }

    resolvedArtifacts.push({
      request: artifact,
      existingArtifact,
    });
  }

  const results: JavaArtifactResolveResponseItem[] = [];

  for (const resolvedArtifact of resolvedArtifacts) {
    if (!resolvedArtifact.existingArtifact) {
      results.push({
        file_name: resolvedArtifact.request.fileName,
        sha256: resolvedArtifact.request.sha256Hex,
        size_bytes: resolvedArtifact.request.sizeBytes,
        artifact_kind: resolvedArtifact.request.artifactKind,
        upload_required: true,
        deduplicated: false,
        artifact: null,
      });
      continue;
    }

    await attachJavaArtifactToUser(
      env,
      userId,
      resolvedArtifact.existingArtifact.id,
      resolvedArtifact.request.fileName,
    );
    const userArtifact = await getUserVisibleJavaArtifactById(
      env,
      userId,
      resolvedArtifact.existingArtifact.id,
    );
    results.push({
      file_name: resolvedArtifact.request.fileName,
      sha256: resolvedArtifact.request.sha256Hex,
      size_bytes: resolvedArtifact.request.sizeBytes,
      artifact_kind: resolvedArtifact.request.artifactKind,
      upload_required: false,
      deduplicated: true,
      artifact: javaUserArtifactResponse(userArtifact),
    });
  }

  return jsonResponse(results);
}

async function uploadJavaArtifact(request: Request, env: Env): Promise<Response> {
  const claims = await authenticateRequest(request, env);
  const userId = Number(claims.sub);
  const metadata = validateJavaArtifactUploadRequest(request);

  if (!request.body) {
    throw new HttpError(400, "missing_artifact_body", "jar upload body is required");
  }

  const existingArtifact = await getJavaArtifactBySha256(env, metadata.sha256Hex);
  if (existingArtifact && existingArtifact.artifact_kind !== metadata.artifactKind) {
    throw new HttpError(
      409,
      "artifact_kind_conflict",
      `artifact ${existingArtifact.id} already exists as ${existingArtifact.artifact_kind}`,
    );
  }
  const requiresStorageUpgrade =
    existingArtifact !== null && existingArtifact.storage_encoding !== "zstd";
  const [inspectionBody, uploadBody] = request.body.tee();
  const inspectPromise = inspectUploadBody(inspectionBody);
  const objectKey = buildJavaArtifactObjectKey(
    metadata.sha256Hex,
    metadata.fileName,
    metadata.contentEncoding,
  );
  const uploadPromise = existingArtifact && !requiresStorageUpgrade
    ? drainReadableStream(uploadBody).then(() => null)
    : env.JAVA_ARTIFACTS_BUCKET.put(objectKey, uploadBody, {
        sha256:
          metadata.contentEncoding === "zstd"
            ? metadata.compressedSha256Hex ?? undefined
            : metadata.sha256Hex,
        httpMetadata: {
          contentType:
            metadata.contentEncoding === "zstd"
              ? "application/octet-stream"
              : metadata.contentType,
          contentEncoding:
            metadata.contentEncoding === "zstd" ? metadata.contentEncoding : undefined,
        },
        customMetadata: {
          sha256_hex: metadata.sha256Hex,
          size_bytes: String(metadata.sizeBytes),
          file_name: metadata.fileName,
          artifact_kind: metadata.artifactKind,
          storage_encoding: metadata.contentEncoding,
          stored_size_bytes:
            metadata.contentEncoding === "zstd"
              ? String(metadata.compressedSizeBytes)
              : String(metadata.sizeBytes),
          compressed_sha256_hex: metadata.compressedSha256Hex ?? "",
          uploaded_by_user_id: String(userId),
        },
      });

  const [inspection, storedObject] = await Promise.all([inspectPromise, uploadPromise]);

  try {
    assertArtifactUploadMatchesDeclaration(metadata, inspection);
  } catch (error) {
    if (!existingArtifact && storedObject) {
      await deleteJavaArtifactObject(env, objectKey);
    }
    throw error;
  }

  let artifact = existingArtifact;
  let deduplicated = Boolean(existingArtifact && !requiresStorageUpgrade);
  let createdArtifact = false;

  if (!artifact) {
    const now = currentUnixTimestamp();
    try {
      const result = await env.DB.prepare(
        `INSERT INTO java_artifacts (
          sha256_hex,
          size_bytes,
          content_type,
          artifact_kind,
          r2_key,
          storage_encoding,
          stored_size_bytes,
          created_by_user_id,
          created_at,
          updated_at
        ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)`,
      )
        .bind(
          metadata.sha256Hex,
          metadata.sizeBytes,
          metadata.contentType,
          metadata.artifactKind,
          objectKey,
          metadata.contentEncoding,
          inspection.sizeBytes,
          userId,
          now,
          now,
        )
        .run();

      artifact = await getJavaArtifactById(env, getLastInsertId(result, "java artifact"));
      createdArtifact = true;
    } catch (error) {
      const concurrentArtifact = await getJavaArtifactBySha256(env, metadata.sha256Hex);
      if (!concurrentArtifact) {
        await deleteJavaArtifactObject(env, objectKey);
        throw error;
      }
      artifact = concurrentArtifact;
      deduplicated = true;
    }
  } else if (requiresStorageUpgrade) {
    artifact = await upgradeJavaArtifactStorageToCompressed(
      env,
      artifact,
      metadata,
      inspection,
      objectKey,
    );
  }

  await attachJavaArtifactToUser(env, userId, artifact.id, metadata.fileName);
  const userArtifact = await getUserVisibleJavaArtifactById(env, userId, artifact.id);

  return jsonResponse(
    {
      ...javaUserArtifactResponse(userArtifact),
      deduplicated,
    },
    createdArtifact ? 201 : 200,
  );
}

async function listJavaApplications(request: Request, env: Env): Promise<Response> {
  const claims = await authenticateRequest(request, env);
  const userId = Number(claims.sub);
  const { results } = await env.DB.prepare(
    `SELECT
      app.id,
      app.owner_user_id,
      app.name,
      app.main_class,
      app.entry_artifact_id,
      app.entry_file_name,
      app.created_at,
      app.updated_at,
      entry.sha256_hex AS entry_sha256_hex,
      entry.size_bytes AS entry_size_bytes,
      entry.content_type AS entry_content_type,
      (
        SELECT COUNT(*)
        FROM java_application_classpath_artifacts classpath
        WHERE classpath.application_id = app.id
      ) AS classpath_count,
      (
        SELECT COUNT(*)
        FROM java_application_native_artifacts native
        WHERE native.application_id = app.id
      ) AS native_count
    FROM java_applications app
    INNER JOIN java_artifacts entry ON entry.id = app.entry_artifact_id
    WHERE app.owner_user_id = ?
    ORDER BY app.updated_at DESC, app.id DESC`,
  )
    .bind(userId)
    .all<JavaApplicationSummaryRow>();

  return jsonResponse(results.map((row) => javaApplicationSummaryResponse(row)));
}

async function getJavaApplication(
  request: Request,
  env: Env,
  applicationId: number,
): Promise<Response> {
  const claims = await authenticateRequest(request, env);
  const application = await getJavaApplicationSummaryById(
    env,
    Number(claims.sub),
    applicationId,
  );
  return jsonResponse(await buildJavaApplicationDetail(env, application));
}

async function createJavaApplication(request: Request, env: Env): Promise<Response> {
  const claims = await authenticateRequest(request, env);
  const userId = Number(claims.sub);
  const payload = await parseJson(request);
  const name = validateJavaApplicationName(asString(payload.name, "name"));
  const mainClass = validateJavaMainClass(asString(payload.main_class, "main_class"));
  const entryArtifactId = asPositiveInteger(payload.entry_artifact_id, "entry_artifact_id");
  const classpathArtifactIds = validateClasspathArtifactIds(payload.classpath_artifact_ids);
  const nativeArtifactIds = validateNativeArtifactIds(payload.native_artifact_ids);

  if (classpathArtifactIds.includes(entryArtifactId)) {
    throw new HttpError(
      400,
      "invalid_classpath_artifacts",
      "classpath jars must not include the entry jar",
    );
  }
  if (nativeArtifactIds.includes(entryArtifactId)) {
    throw new HttpError(
      400,
      "invalid_native_artifacts",
      "native jars must not include the entry jar",
    );
  }
  if (nativeArtifactIds.some((artifactId) => classpathArtifactIds.includes(artifactId))) {
    throw new HttpError(
      400,
      "invalid_native_artifacts",
      "native jars must not overlap with classpath jars",
    );
  }

  const entryArtifact = await getUserVisibleJavaArtifactById(env, userId, entryArtifactId);
  const classpathArtifacts = await loadUserVisibleJavaArtifacts(env, userId, classpathArtifactIds);
  const nativeArtifacts = await loadUserVisibleJavaArtifacts(env, userId, nativeArtifactIds);

  if (entryArtifact.artifact_kind !== "java-archive") {
    throw new HttpError(
      400,
      "invalid_entry_artifact",
      "entry_artifact_id must reference a Java archive",
    );
  }
  if (classpathArtifacts.some((artifact) => artifact.artifact_kind !== "java-archive")) {
    throw new HttpError(
      400,
      "invalid_classpath_artifacts",
      "classpath_artifact_ids must only reference Java archives",
    );
  }
  if (nativeArtifacts.some((artifact) => artifact.artifact_kind !== "native-library")) {
    throw new HttpError(
      400,
      "invalid_native_artifacts",
      "native_artifact_ids must only reference native libraries",
    );
  }
  const now = currentUnixTimestamp();

  const result = await env.DB.prepare(
    `INSERT INTO java_applications (
      owner_user_id,
      name,
      main_class,
      entry_artifact_id,
      entry_file_name,
      created_at,
      updated_at
    ) VALUES (?, ?, ?, ?, ?, ?, ?)`,
  )
    .bind(userId, name, mainClass, entryArtifact.id, entryArtifact.file_name, now, now)
    .run();

  const applicationId = getLastInsertId(result, "java application");

  try {
    for (const [position, artifact] of classpathArtifacts.entries()) {
      await env.DB.prepare(
        `INSERT INTO java_application_classpath_artifacts (
          application_id,
          artifact_id,
          file_name,
          position,
          created_at
        ) VALUES (?, ?, ?, ?, ?)`,
      )
        .bind(applicationId, artifact.id, artifact.file_name, position, now)
        .run();
    }

    for (const [position, artifact] of nativeArtifacts.entries()) {
      await env.DB.prepare(
        `INSERT INTO java_application_native_artifacts (
          application_id,
          artifact_id,
          file_name,
          position,
          created_at
        ) VALUES (?, ?, ?, ?, ?)`,
      )
        .bind(applicationId, artifact.id, artifact.file_name, position, now)
        .run();
    }
  } catch (error) {
    await env.DB.prepare(
      "DELETE FROM java_application_classpath_artifacts WHERE application_id = ?",
    )
      .bind(applicationId)
      .run();
    await env.DB.prepare(
      "DELETE FROM java_application_native_artifacts WHERE application_id = ?",
    )
      .bind(applicationId)
      .run();
    await env.DB.prepare("DELETE FROM java_applications WHERE id = ? AND owner_user_id = ?")
      .bind(applicationId, userId)
      .run();
    throw error;
  }

  const application = await getJavaApplicationSummaryById(env, userId, applicationId);
  return jsonResponse(await buildJavaApplicationDetail(env, application), 201);
}

async function listRuntimeReports(request: Request, env: Env): Promise<Response> {
  const claims = await authenticateRequest(request, env);
  const userId = Number(claims.sub);
  const cacheKey = await runtimeReportsListCacheKey(env, userId);
  const cached = await readJsonFromKv<RuntimeReportListItem[]>(env, cacheKey);
  if (cached) {
    return jsonResponse(cached);
  }

  const { results } = await env.DB.prepare(
    "SELECT id, user_id, name, notes, report_json, report_r2_key, created_at, updated_at FROM runtime_report_snapshots WHERE user_id = ? ORDER BY created_at DESC, id DESC",
  )
    .bind(userId)
    .all<RuntimeReportSnapshotRow>();

  const payload = results.map(buildRuntimeReportListItem);
  await writeJsonToKv(env, cacheKey, payload);
  return jsonResponse(payload);
}

async function getRuntimeReport(
  request: Request,
  env: Env,
  reportId: number,
): Promise<Response> {
  const claims = await authenticateRequest(request, env);
  const userId = Number(claims.sub);
  const report = await getRuntimeReportById(env, userId, reportId);
  const cacheKey = runtimeReportDetailCacheKey(userId, report.id, report.updated_at);
  const cached = await readJsonFromKv<RuntimeReportDetail>(env, cacheKey);
  if (cached) {
    return jsonResponse(cached);
  }

  const payload = await runtimeReportDetail(env, report);
  await writeJsonToKv(env, cacheKey, payload);
  return jsonResponse(payload);
}

async function createRuntimeReport(request: Request, env: Env): Promise<Response> {
  const claims = await authenticateRequest(request, env);
  const userId = Number(claims.sub);
  const payload = await parseJson(request);
  const name = validateSnapshotName(asString(payload.name, "name"));
  const notes = normalizeNullableText(payload.notes);
  const reportJson = serializeReportPayload(payload.report);
  const now = currentUnixTimestamp();
  const reportR2Key = await writeRuntimeReportToR2(
    env,
    userId,
    reportJson,
    now,
  );

  let result: { meta?: { changes?: number; last_row_id?: number } };
  try {
    result = await env.DB.prepare(
      "INSERT INTO runtime_report_snapshots (user_id, name, notes, report_json, report_r2_key, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?)",
    )
      .bind(userId, name, notes, reportJson, reportR2Key, now, now)
      .run();
  } catch (error) {
    await deleteRuntimeReportObject(env, reportR2Key);
    throw error;
  }

  const snapshotId = getLastInsertId(result, "runtime report snapshot");
  const snapshot = await getRuntimeReportById(env, userId, snapshotId);
  return jsonResponse(await runtimeReportDetail(env, snapshot), 201);
}

async function updateRuntimeReport(
  request: Request,
  env: Env,
  reportId: number,
): Promise<Response> {
  const claims = await authenticateRequest(request, env);
  const userId = Number(claims.sub);
  const existing = await getRuntimeReportById(env, userId, reportId);
  const payload = await parseJson(request);

  const name =
    payload.name === undefined
      ? existing.name
      : validateSnapshotName(asString(payload.name, "name"));
  const notes =
    payload.notes === undefined ? existing.notes : normalizeNullableText(payload.notes);
  const hasUpdatedReport = payload.report !== undefined;
  const reportJson =
    payload.report === undefined ? existing.report_json : serializeReportPayload(payload.report);
  const updatedAt = currentUnixTimestamp();
  const reportR2Key = hasUpdatedReport
    ? await writeRuntimeReportToR2(env, userId, reportJson, updatedAt)
    : existing.report_r2_key;

  try {
    await env.DB.prepare(
      "UPDATE runtime_report_snapshots SET name = ?, notes = ?, report_json = ?, report_r2_key = ?, updated_at = ? WHERE id = ? AND user_id = ?",
    )
      .bind(name, notes, reportJson, reportR2Key, updatedAt, reportId, userId)
      .run();
  } catch (error) {
    if (hasUpdatedReport && reportR2Key !== existing.report_r2_key) {
      await deleteRuntimeReportObject(env, reportR2Key);
    }
    throw error;
  }

  if (hasUpdatedReport && reportR2Key !== existing.report_r2_key) {
    await deleteRuntimeReportObject(env, existing.report_r2_key);
  }

  const updated = await getRuntimeReportById(env, userId, reportId);
  return jsonResponse(await runtimeReportDetail(env, updated));
}

async function deleteRuntimeReport(
  request: Request,
  env: Env,
  reportId: number,
): Promise<Response> {
  const claims = await authenticateRequest(request, env);
  const userId = Number(claims.sub);
  const existing = await getRuntimeReportById(env, userId, reportId);

  await env.DB.prepare(
    "DELETE FROM runtime_report_snapshots WHERE id = ? AND user_id = ?",
  )
    .bind(reportId, userId)
    .run();

  await deleteRuntimeReportObject(env, existing.report_r2_key);

  return jsonResponse({
    id: reportId,
    deleted: true,
  });
}

async function authenticateRequest(request: Request, env: Env): Promise<JwtClaims> {
  assertJwtSecretConfigured(env);
  const authorization = request.headers.get("authorization");
  if (!authorization) {
    throw new HttpError(401, "missing_authorization", "authorization header is required");
  }

  const [scheme, token] = authorization.split(" ");
  if (scheme !== "Bearer" || !token) {
    throw new HttpError(401, "invalid_authorization", "authorization must use Bearer token");
  }

  return verifyJwt(token, env.JWT_SECRET, env.JWT_ISSUER ?? "jvmsense3-serverless-backend");
}

async function buildAuthResponse(env: Env, user: UserRow) {
  const issuedAt = currentUnixTimestamp();
  const expiresAt = issuedAt + parseIntOrDefault(env.JWT_TTL_SECONDS, 86_400);
  const claims: JwtClaims = {
    sub: String(user.id),
    username: user.username,
    email: user.email,
    iss: env.JWT_ISSUER ?? "jvmsense3-serverless-backend",
    iat: issuedAt,
    exp: expiresAt,
  };

  return {
    token: await signJwt(claims, env.JWT_SECRET),
    token_type: "Bearer",
    expires_at: expiresAt,
    user: {
      id: user.id,
      username: user.username,
      email: user.email,
      created_at: user.created_at,
    },
  };
}

async function getUserById(env: Env, userId: number): Promise<UserRow> {
  const user = await env.DB.prepare(
    "SELECT id, username, email, password_hash, created_at, updated_at FROM users WHERE id = ? LIMIT 1",
  )
    .bind(userId)
    .first<UserRow>();

  if (!user) {
    throw new HttpError(500, "user_lookup_failed", "failed to load inserted user");
  }

  return user;
}

async function getJavaArtifactBySha256(
  env: Env,
  sha256Hex: string,
): Promise<JavaArtifactRow | null> {
  return env.DB.prepare(
    `SELECT
      id,
      sha256_hex,
      size_bytes,
      content_type,
      artifact_kind,
      r2_key,
      storage_encoding,
      stored_size_bytes,
      created_by_user_id,
      created_at,
      updated_at
    FROM java_artifacts
    WHERE sha256_hex = ?
    LIMIT 1`,
  )
    .bind(sha256Hex)
    .first<JavaArtifactRow>();
}

async function getJavaArtifactById(env: Env, artifactId: number): Promise<JavaArtifactRow> {
  const artifact = await env.DB.prepare(
    `SELECT
      id,
      sha256_hex,
      size_bytes,
      content_type,
      artifact_kind,
      r2_key,
      storage_encoding,
      stored_size_bytes,
      created_by_user_id,
      created_at,
      updated_at
    FROM java_artifacts
    WHERE id = ?
    LIMIT 1`,
  )
    .bind(artifactId)
    .first<JavaArtifactRow>();

  if (!artifact) {
    throw new HttpError(404, "java_artifact_not_found", `java artifact ${artifactId} not found`);
  }

  return artifact;
}

async function attachJavaArtifactToUser(
  env: Env,
  userId: number,
  artifactId: number,
  fileName: string,
): Promise<void> {
  const now = currentUnixTimestamp();
  await env.DB.prepare(
    `INSERT INTO java_user_artifacts (
      user_id,
      artifact_id,
      file_name,
      created_at,
      updated_at
    ) VALUES (?, ?, ?, ?, ?)
    ON CONFLICT(user_id, artifact_id) DO UPDATE SET
      file_name = excluded.file_name,
      updated_at = excluded.updated_at`,
  )
    .bind(userId, artifactId, fileName, now, now)
    .run();
}

async function getUserVisibleJavaArtifactById(
  env: Env,
  userId: number,
  artifactId: number,
): Promise<JavaUserArtifactRow> {
  const artifact = await env.DB.prepare(
    `SELECT
      a.id,
      a.sha256_hex,
      a.size_bytes,
      a.content_type,
      a.artifact_kind,
      a.r2_key,
      a.storage_encoding,
      a.stored_size_bytes,
      a.created_by_user_id,
      a.created_at,
      a.updated_at,
      ua.file_name,
      ua.created_at AS linked_created_at,
      ua.updated_at AS linked_updated_at
    FROM java_user_artifacts ua
    INNER JOIN java_artifacts a ON a.id = ua.artifact_id
    WHERE ua.user_id = ? AND ua.artifact_id = ?
    LIMIT 1`,
  )
    .bind(userId, artifactId)
    .first<JavaUserArtifactRow>();

  if (!artifact) {
    throw new HttpError(
      404,
      "java_artifact_not_found",
      `java artifact ${artifactId} not found for this developer`,
    );
  }

  return artifact;
}

async function loadUserVisibleJavaArtifacts(
  env: Env,
  userId: number,
  artifactIds: number[],
): Promise<JavaUserArtifactRow[]> {
  const artifacts: JavaUserArtifactRow[] = [];
  for (const artifactId of artifactIds) {
    artifacts.push(await getUserVisibleJavaArtifactById(env, userId, artifactId));
  }
  return artifacts;
}

async function getJavaApplicationSummaryById(
  env: Env,
  userId: number,
  applicationId: number,
): Promise<JavaApplicationSummaryRow> {
  const application = await env.DB.prepare(
    `SELECT
      app.id,
      app.owner_user_id,
      app.name,
      app.main_class,
      app.entry_artifact_id,
      app.entry_file_name,
      app.created_at,
      app.updated_at,
      entry.sha256_hex AS entry_sha256_hex,
      entry.size_bytes AS entry_size_bytes,
      entry.content_type AS entry_content_type,
      (
        SELECT COUNT(*)
        FROM java_application_classpath_artifacts classpath
        WHERE classpath.application_id = app.id
      ) AS classpath_count,
      (
        SELECT COUNT(*)
        FROM java_application_native_artifacts native
        WHERE native.application_id = app.id
      ) AS native_count
    FROM java_applications app
    INNER JOIN java_artifacts entry ON entry.id = app.entry_artifact_id
    WHERE app.owner_user_id = ? AND app.id = ?
    LIMIT 1`,
  )
    .bind(userId, applicationId)
    .first<JavaApplicationSummaryRow>();

  if (!application) {
    throw new HttpError(
      404,
      "java_application_not_found",
      `java application ${applicationId} not found`,
    );
  }

  return application;
}

async function loadJavaApplicationClasspathArtifacts(
  env: Env,
  applicationId: number,
): Promise<JavaClasspathArtifactRow[]> {
  const { results } = await env.DB.prepare(
    `SELECT
      classpath.application_id,
      classpath.artifact_id,
      classpath.file_name,
      classpath.position,
      artifact.sha256_hex,
      artifact.size_bytes,
      artifact.content_type
    FROM java_application_classpath_artifacts classpath
    INNER JOIN java_artifacts artifact ON artifact.id = classpath.artifact_id
    WHERE classpath.application_id = ?
    ORDER BY classpath.position ASC, classpath.artifact_id ASC`,
  )
    .bind(applicationId)
    .all<JavaClasspathArtifactRow>();

  return results;
}

async function loadJavaApplicationNativeArtifacts(
  env: Env,
  applicationId: number,
): Promise<JavaNativeArtifactRow[]> {
  const { results } = await env.DB.prepare(
    `SELECT
      native.application_id,
      native.artifact_id,
      native.file_name,
      native.position,
      artifact.sha256_hex,
      artifact.size_bytes,
      artifact.content_type
    FROM java_application_native_artifacts native
    INNER JOIN java_artifacts artifact ON artifact.id = native.artifact_id
    WHERE native.application_id = ?
    ORDER BY native.position ASC, native.artifact_id ASC`,
  )
    .bind(applicationId)
    .all<JavaNativeArtifactRow>();

  return results;
}

async function buildJavaApplicationDetail(
  env: Env,
  application: JavaApplicationSummaryRow,
): Promise<JavaApplicationDetail> {
  const classpath = await loadJavaApplicationClasspathArtifacts(env, application.id);
  const native = await loadJavaApplicationNativeArtifacts(env, application.id);
  return {
    ...javaApplicationSummaryResponse(application),
    classpath: classpath.map((artifact) => ({
      artifact_id: artifact.artifact_id,
      file_name: artifact.file_name,
      position: artifact.position,
      sha256: artifact.sha256_hex,
      size_bytes: artifact.size_bytes,
      content_type: artifact.content_type,
    })),
    native: native.map((artifact) => ({
      artifact_id: artifact.artifact_id,
      file_name: artifact.file_name,
      position: artifact.position,
      sha256: artifact.sha256_hex,
      size_bytes: artifact.size_bytes,
      content_type: artifact.content_type,
    })),
  };
}

async function getRuntimeReportById(
  env: Env,
  userId: number,
  reportId: number,
): Promise<RuntimeReportSnapshotRow> {
  const report = await env.DB.prepare(
    "SELECT id, user_id, name, notes, report_json, report_r2_key, created_at, updated_at FROM runtime_report_snapshots WHERE id = ? AND user_id = ? LIMIT 1",
  )
    .bind(reportId, userId)
    .first<RuntimeReportSnapshotRow>();

  if (!report) {
    throw new HttpError(404, "runtime_report_not_found", `runtime report ${reportId} not found`);
  }

  return report;
}

async function getRuntimeReportListVersion(
  env: Env,
  userId: number,
): Promise<RuntimeReportListVersionRow> {
  const version = await env.DB.prepare(
    "SELECT COUNT(*) AS total, MAX(updated_at) AS max_updated_at FROM runtime_report_snapshots WHERE user_id = ?",
  )
    .bind(userId)
    .first<RuntimeReportListVersionRow>();

  return {
    total: version?.total ?? 0,
    max_updated_at: version?.max_updated_at ?? 0,
  };
}

async function runtimeReportDetail(env: Env, report: RuntimeReportSnapshotRow) {
  return {
    id: report.id,
    name: report.name,
    notes: report.notes,
    created_at: report.created_at,
    updated_at: report.updated_at,
    report: await loadRuntimeReportPayload(env, report),
  };
}

function buildRuntimeReportListItem(report: RuntimeReportSnapshotRow): RuntimeReportListItem {
  const storedReport = deserializeStoredReport(report.report_json);
  return {
    id: report.id,
    name: report.name,
    notes: report.notes,
    created_at: report.created_at,
    updated_at: report.updated_at,
    jvm_path: stringOrNull(storedReport.jvm_path),
    generated_class_count: Array.isArray(storedReport.generated_classes)
      ? storedReport.generated_classes.length
      : 0,
  };
}

async function parseJson(request: Request): Promise<Record<string, unknown>> {
  try {
    const payload = await request.json<unknown>();
    if (!payload || typeof payload !== "object" || Array.isArray(payload)) {
      throw new HttpError(400, "invalid_json_body", "request body must be a JSON object");
    }
    return payload as Record<string, unknown>;
  } catch (error) {
    if (error instanceof HttpError) {
      throw error;
    }
    throw new HttpError(400, "invalid_json_body", "request body must be valid JSON");
  }
}

function asString(value: unknown, field: string): string {
  if (typeof value !== "string") {
    throw new HttpError(400, "invalid_field", `${field} must be a string`);
  }
  return value;
}

function validateUsername(input: string): string {
  const value = input.trim();
  if (value.length < 3 || value.length > 32) {
    throw new HttpError(400, "invalid_username", "username length must be between 3 and 32");
  }
  if (!/^[A-Za-z0-9._-]+$/.test(value)) {
    throw new HttpError(
      400,
      "invalid_username",
      "username may only contain letters, numbers, '.', '_' and '-'",
    );
  }
  return value;
}

function validateEmail(input: string): string {
  const value = input.trim().toLowerCase();
  if (!/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(value)) {
    throw new HttpError(400, "invalid_email", "email format is invalid");
  }
  return value;
}

function validatePassword(input: string): string {
  if (input.length < 8) {
    throw new HttpError(400, "invalid_password", "password must be at least 8 characters");
  }
  return input;
}

function validateSnapshotName(input: string): string {
  const value = input.trim();
  if (!value) {
    throw new HttpError(400, "invalid_name", "name must not be empty");
  }
  if (value.length > 120) {
    throw new HttpError(400, "invalid_name", "name must be 120 characters or fewer");
  }
  return value;
}

function validateJavaApplicationName(input: string): string {
  const value = input.trim();
  if (!value) {
    throw new HttpError(400, "invalid_application_name", "application name must not be empty");
  }
  if (value.length > 120) {
    throw new HttpError(
      400,
      "invalid_application_name",
      "application name must be 120 characters or fewer",
    );
  }
  return value;
}

function validateJavaMainClass(input: string): string {
  const value = input.trim();
  if (
    !/^[A-Za-z_$][A-Za-z0-9_$]*(\.[A-Za-z_$][A-Za-z0-9_$]*)*$/.test(value)
  ) {
    throw new HttpError(
      400,
      "invalid_main_class",
      "main_class must be a valid fully-qualified Java class name",
    );
  }
  return value;
}

function asPositiveInteger(value: unknown, field: string): number {
  if (typeof value !== "number" || !Number.isInteger(value) || value <= 0) {
    throw new HttpError(400, "invalid_field", `${field} must be a positive integer`);
  }
  return value;
}

function validateClasspathArtifactIds(value: unknown): number[] {
  if (value === undefined) {
    return [];
  }
  if (!Array.isArray(value)) {
    throw new HttpError(
      400,
      "invalid_classpath_artifacts",
      "classpath_artifact_ids must be an array of artifact ids",
    );
  }
  if (value.length > MAX_CLASSPATH_ARTIFACTS) {
    throw new HttpError(
      400,
      "invalid_classpath_artifacts",
      `classpath_artifact_ids must contain at most ${MAX_CLASSPATH_ARTIFACTS} jars`,
    );
  }

  const ids = value.map((entry) => asPositiveInteger(entry, "classpath_artifact_ids[]"));
  const uniqueIds = new Set(ids);
  if (uniqueIds.size !== ids.length) {
    throw new HttpError(
      400,
      "invalid_classpath_artifacts",
      "classpath_artifact_ids must not contain duplicates",
    );
  }

  return ids;
}

function validateNativeArtifactIds(value: unknown): number[] {
  if (value === undefined) {
    return [];
  }
  if (!Array.isArray(value)) {
    throw new HttpError(
      400,
      "invalid_native_artifacts",
      "native_artifact_ids must be an array of artifact ids",
    );
  }
  if (value.length > MAX_NATIVE_ARTIFACTS) {
    throw new HttpError(
      400,
      "invalid_native_artifacts",
      `native_artifact_ids must contain at most ${MAX_NATIVE_ARTIFACTS} jars`,
    );
  }

  const ids = value.map((entry) => asPositiveInteger(entry, "native_artifact_ids[]"));
  const uniqueIds = new Set(ids);
  if (uniqueIds.size !== ids.length) {
    throw new HttpError(
      400,
      "invalid_native_artifacts",
      "native_artifact_ids must not contain duplicates",
    );
  }

  return ids;
}

function normalizeNullableText(value: unknown): string | null {
  if (value === undefined || value === null) {
    return null;
  }
  if (typeof value !== "string") {
    throw new HttpError(400, "invalid_notes", "notes must be a string or null");
  }
  const normalized = value.trim();
  return normalized ? normalized : null;
}

function serializeReportPayload(value: unknown): string {
  if (!value || typeof value !== "object" || Array.isArray(value)) {
    throw new HttpError(400, "invalid_report", "report must be a JSON object");
  }
  return JSON.stringify(value);
}

function deserializeStoredReport(value: string): Record<string, unknown> {
  try {
    const parsed = JSON.parse(value) as unknown;
    if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) {
      throw new Error("stored report is not an object");
    }
    return parsed as Record<string, unknown>;
  } catch {
    throw new HttpError(500, "invalid_stored_report", "stored runtime report is invalid");
  }
}

async function loadRuntimeReportPayload(
  env: Env,
  report: RuntimeReportSnapshotRow,
): Promise<Record<string, unknown>> {
  if (report.report_r2_key) {
    try {
      const stored = await env.REPORTS_BUCKET.get(report.report_r2_key);
      if (stored) {
        return deserializeStoredReport(await stored.text());
      }
    } catch {
      // Fall back to D1 so legacy and transient R2 failures remain readable.
    }
  }

  return deserializeStoredReport(report.report_json);
}

async function writeRuntimeReportToR2(
  env: Env,
  userId: number,
  reportJson: string,
  timestamp: number,
): Promise<string> {
  const objectKey = buildRuntimeReportObjectKey(userId, timestamp);
  try {
    await env.REPORTS_BUCKET.put(objectKey, reportJson, {
      httpMetadata: {
        contentType: "application/json; charset=utf-8",
      },
      customMetadata: {
        user_id: String(userId),
        stored_at: String(timestamp),
      },
    });
  } catch {
    throw new HttpError(
      500,
      "runtime_report_storage_failed",
      "failed to persist runtime report to object storage",
    );
  }

  return objectKey;
}

async function deleteRuntimeReportObject(env: Env, objectKey: string | null): Promise<void> {
  if (!objectKey) {
    return;
  }

  try {
    await env.REPORTS_BUCKET.delete(objectKey);
  } catch {
    // Keep the API successful even if object cleanup needs manual repair.
  }
}

function validateJavaArtifactUploadRequest(request: Request): JavaArtifactUploadRequest {
  const artifactKind = normalizeArtifactKind(
    request.headers.get("x-artifact-kind"),
  );
  const fileName = validateArtifactFileName(
    request.headers.get("x-artifact-filename"),
    artifactKind,
  );
  const sha256Hex = validateSha256Hex(request.headers.get("x-artifact-sha256"));
  const sizeBytes = validateArtifactSizeHeader(
    request.headers.get("x-artifact-size"),
  );
  const contentEncoding = normalizeArtifactContentEncoding(
    request.headers.get("content-encoding"),
  );
  const compressedSha256Hex =
    contentEncoding === "zstd"
      ? validateSha256Hex(
          request.headers.get("x-artifact-compressed-sha256"),
          "x-artifact-compressed-sha256",
        )
      : null;
  const compressedSizeBytes =
    contentEncoding === "zstd"
      ? validateCompressedArtifactSizeHeader(
          request.headers.get("x-artifact-compressed-size"),
        )
      : null;
  const contentLength = request.headers.get("content-length");
  if (contentLength) {
    const parsedLength = parsePositiveIntegerHeader(contentLength, "content-length");
    const expectedLength =
      contentEncoding === "zstd" ? compressedSizeBytes ?? 0 : sizeBytes;
    if (parsedLength !== expectedLength) {
      throw new HttpError(
        400,
        "invalid_artifact_size",
        contentEncoding === "zstd"
          ? "content-length must match x-artifact-compressed-size"
          : "content-length must match x-artifact-size",
      );
    }
  }

  if (contentEncoding !== "zstd") {
    throw new HttpError(
      400,
      "invalid_artifact_content_encoding",
      "java artifact uploads must use zstd compression",
    );
  }

  return {
    artifactKind,
    fileName,
    sha256Hex,
    sizeBytes,
    compressedSha256Hex,
    compressedSizeBytes,
    contentType: normalizeArtifactContentType(
      request.headers.get("content-type"),
      artifactKind,
    ),
    contentEncoding,
  };
}

function validateJavaArtifactResolvePayload(
  payload: Record<string, unknown>,
): JavaArtifactResolveRequestItem[] {
  const rawArtifacts = payload.artifacts;
  if (!Array.isArray(rawArtifacts) || rawArtifacts.length === 0) {
    throw new HttpError(
      400,
      "invalid_artifact_resolve_payload",
      "artifacts must be a non-empty array",
    );
  }
  if (rawArtifacts.length > 128) {
    throw new HttpError(
      400,
      "invalid_artifact_resolve_payload",
      "artifacts must not contain more than 128 entries",
    );
  }

  return rawArtifacts.map((rawArtifact, index) =>
    validateJavaArtifactResolveEntry(rawArtifact, index)
  );
}

function validateJavaArtifactResolveEntry(
  value: unknown,
  index: number,
): JavaArtifactResolveRequestItem {
  if (!value || typeof value !== "object" || Array.isArray(value)) {
    throw new HttpError(
      400,
      "invalid_artifact_resolve_payload",
      `artifacts[${index}] must be an object`,
    );
  }

  const record = value as Record<string, unknown>;
  const artifactKind = normalizeArtifactKind(
    stringOrNull(record.artifact_kind),
  );
  return {
    fileName: validateArtifactFileName(stringOrNull(record.file_name), artifactKind),
    sha256Hex: validateSha256Hex(stringOrNull(record.sha256)),
    sizeBytes: validateResolveArtifactSize(record.size_bytes),
    artifactKind,
  };
}

async function inspectUploadBody(
  stream: ReadableStream<unknown>,
): Promise<InspectedUploadBody> {
  const digestStream = new crypto.DigestStream("SHA-256");
  const capturedPrefix = new Uint8Array(4);
  let capturedLength = 0;
  let sizeBytes = 0;

  await stream
    .pipeThrough(
      new TransformStream<unknown, Uint8Array>({
        transform(chunk, controller) {
          const bytes = toUint8Array(chunk);
          sizeBytes += bytes.byteLength;
          if (capturedLength < capturedPrefix.length) {
            const remaining = capturedPrefix.length - capturedLength;
            const prefixChunk = bytes.subarray(0, Math.min(bytes.byteLength, remaining));
            capturedPrefix.set(prefixChunk, capturedLength);
            capturedLength += prefixChunk.byteLength;
          }
          controller.enqueue(bytes);
        },
      }),
    )
    .pipeTo(digestStream);

  const digest = new Uint8Array(await digestStream.digest);
  return {
    sha256Hex: bytesToHex(digest),
    sizeBytes,
    prefixBytes: capturedPrefix.subarray(0, capturedLength),
  };
}

async function drainReadableStream(stream: ReadableStream<unknown>): Promise<void> {
  await stream.pipeTo(
    new WritableStream<unknown>({
      write() {
        return Promise.resolve();
      },
    }),
  );
}

function assertArtifactUploadMatchesDeclaration(
  metadata: JavaArtifactUploadRequest,
  inspection: InspectedUploadBody,
): void {
  if (metadata.contentEncoding === "zstd") {
    if (inspection.sizeBytes !== metadata.compressedSizeBytes) {
      throw new HttpError(
        400,
        "invalid_artifact_size",
        "compressed artifact size does not match x-artifact-compressed-size",
      );
    }

    if (inspection.sha256Hex !== metadata.compressedSha256Hex) {
      throw new HttpError(
        400,
        "invalid_artifact_hash",
        "compressed artifact SHA-256 does not match x-artifact-compressed-sha256",
      );
    }

    if (!looksLikeZstdFrame(inspection.prefixBytes)) {
      throw new HttpError(
        400,
        "invalid_artifact_compression",
        "uploaded file is not a valid zstd frame",
      );
    }
    return;
  }

  if (inspection.sizeBytes !== metadata.sizeBytes) {
    throw new HttpError(
      400,
      "invalid_artifact_size",
      "jar size does not match x-artifact-size",
    );
  }

  if (inspection.sha256Hex !== metadata.sha256Hex) {
    throw new HttpError(
      400,
      "invalid_artifact_hash",
      "jar SHA-256 does not match x-artifact-sha256",
    );
  }

  if (!looksLikeJarArchive(inspection.prefixBytes)) {
    throw new HttpError(400, "invalid_jar", "uploaded file is not a valid JAR/ZIP archive");
  }
}

async function deleteJavaArtifactObject(env: Env, objectKey: string): Promise<void> {
  try {
    await env.JAVA_ARTIFACTS_BUCKET.delete(objectKey);
  } catch {
    // Best effort cleanup when upload verification fails after an R2 write attempt.
  }
}

async function upgradeJavaArtifactStorageToCompressed(
  env: Env,
  artifact: JavaArtifactRow,
  metadata: JavaArtifactUploadRequest,
  inspection: InspectedUploadBody,
  objectKey: string,
): Promise<JavaArtifactRow> {
  try {
    await env.DB.prepare(
      `UPDATE java_artifacts
      SET
        r2_key = ?,
        storage_encoding = ?,
        stored_size_bytes = ?,
        updated_at = ?
      WHERE id = ?`,
    )
      .bind(
        objectKey,
        metadata.contentEncoding,
        inspection.sizeBytes,
        currentUnixTimestamp(),
        artifact.id,
      )
      .run();
  } catch (error) {
    const concurrentArtifact = await getJavaArtifactById(env, artifact.id);
    if (
      concurrentArtifact.r2_key !== objectKey ||
      concurrentArtifact.storage_encoding !== "zstd"
    ) {
      await deleteJavaArtifactObject(env, objectKey);
      throw error;
    }
  }

  if (artifact.r2_key !== objectKey) {
    await deleteJavaArtifactObject(env, artifact.r2_key);
  }

  return getJavaArtifactById(env, artifact.id);
}

async function readJsonFromKv<T>(env: Env, key: string): Promise<T | null> {
  try {
    const raw = await env.REPORTS_CACHE.get(key, { type: "text" });
    if (!raw) {
      return null;
    }
    return JSON.parse(raw) as T;
  } catch {
    return null;
  }
}

async function writeJsonToKv(env: Env, key: string, value: unknown): Promise<void> {
  try {
    await env.REPORTS_CACHE.put(key, JSON.stringify(value), {
      expirationTtl: REPORTS_CACHE_TTL_SECONDS,
    });
  } catch {
    // Cache failures should not fail the primary request path.
  }
}

function buildRuntimeReportObjectKey(userId: number, timestamp: number): string {
  return `runtime-reports/${userId}/${timestamp}-${crypto.randomUUID()}.json`;
}

function buildJavaArtifactObjectKey(
  sha256Hex: string,
  fileName: string,
  contentEncoding: JavaArtifactStorageEncoding,
): string {
  const extension = normalizedArtifactExtension(fileName);
  return contentEncoding === "zstd"
    ? `java-artifacts/${sha256Hex}${extension}.zst`
    : `java-artifacts/${sha256Hex}${extension}`;
}

async function runtimeReportsListCacheKey(env: Env, userId: number): Promise<string> {
  const version = await getRuntimeReportListVersion(env, userId);
  return `runtime-reports:list:${userId}:${version.total}:${version.max_updated_at ?? 0}`;
}

function runtimeReportDetailCacheKey(
  userId: number,
  reportId: number,
  updatedAt: number,
): string {
  return `runtime-reports:detail:${userId}:${reportId}:${updatedAt}`;
}

function stringOrNull(value: unknown): string | null {
  return typeof value === "string" ? value : null;
}

function javaUserArtifactResponse(row: JavaUserArtifactRow): JavaArtifactResponse {
  return {
    id: row.id,
    sha256: row.sha256_hex,
    size_bytes: row.size_bytes,
    content_type: row.content_type,
    file_name: row.file_name,
    artifact_kind: row.artifact_kind,
    storage_encoding: row.storage_encoding,
    stored_size_bytes: row.stored_size_bytes,
    created_at: row.linked_created_at,
    updated_at: row.linked_updated_at,
  };
}

function javaApplicationSummaryResponse(
  row: JavaApplicationSummaryRow,
): JavaApplicationSummary {
  return {
    id: row.id,
    name: row.name,
    main_class: row.main_class,
    created_at: row.created_at,
    updated_at: row.updated_at,
    entry_artifact: {
      artifact_id: row.entry_artifact_id,
      file_name: row.entry_file_name,
      sha256: row.entry_sha256_hex,
      size_bytes: row.entry_size_bytes,
      content_type: row.entry_content_type,
    },
    classpath_count: row.classpath_count,
    native_count: row.native_count,
  };
}

function validateArtifactFileName(
  value: string | null,
  artifactKind: DeveloperArtifactKind,
): string {
  if (!value) {
    throw new HttpError(
      400,
      "missing_artifact_filename",
      "x-artifact-filename header is required",
    );
  }
  const normalized = value.trim();
  const isValidName =
    artifactKind === "java-archive"
      ? /\.jar$/i.test(normalized)
      : /\.(dll|so|dylib)$/i.test(normalized);
  if (!normalized || normalized.length > 255 || !isValidName) {
    throw new HttpError(
      400,
      "invalid_artifact_filename",
      artifactKind === "java-archive"
        ? "x-artifact-filename must be a .jar filename up to 255 characters"
        : "x-artifact-filename must be a .dll, .so or .dylib filename up to 255 characters",
    );
  }
  return normalized;
}

function validateSha256Hex(value: string | null, field = "x-artifact-sha256"): string {
  if (!value || !/^[A-Fa-f0-9]{64}$/.test(value)) {
    throw new HttpError(
      400,
      "invalid_artifact_hash",
      `${field} must be a 64-character hexadecimal SHA-256 hash`,
    );
  }
  return value.toLowerCase();
}

function validateArtifactSizeHeader(value: string | null): number {
  return parsePositiveIntegerHeader(value, "x-artifact-size");
}

function validateCompressedArtifactSizeHeader(value: string | null): number {
  return parsePositiveIntegerHeader(
    value,
    "x-artifact-compressed-size",
    MAX_COMPRESSED_JAVA_ARTIFACT_BYTES,
  );
}

function validateResolveArtifactSize(value: unknown): number {
  if (typeof value !== "number" || !Number.isSafeInteger(value)) {
    throw new HttpError(400, "invalid_artifact_size", "size_bytes must be a positive integer");
  }

  return parsePositiveIntegerHeader(String(value), "size_bytes");
}

function parsePositiveIntegerHeader(
  value: string | null,
  field: string,
  maxBytes = MAX_JAVA_ARTIFACT_BYTES,
): number {
  if (!value) {
    throw new HttpError(400, "missing_header", `${field} header is required`);
  }
  const parsed = Number.parseInt(value, 10);
  if (!Number.isSafeInteger(parsed) || parsed <= 0 || parsed > maxBytes) {
    throw new HttpError(
      400,
      "invalid_artifact_size",
      `${field} must be a positive integer not exceeding ${maxBytes} bytes`,
    );
  }
  return parsed;
}

function normalizeArtifactContentType(
  value: string | null,
  artifactKind: DeveloperArtifactKind,
): string {
  if (!value) {
    return artifactKind === "java-archive"
      ? "application/java-archive"
      : "application/octet-stream";
  }
  const normalized = value.split(";")[0].trim().toLowerCase();
  if (artifactKind === "java-archive") {
    if (
      normalized !== "application/java-archive" &&
      normalized !== "application/x-java-archive" &&
      normalized !== "application/octet-stream"
    ) {
      throw new HttpError(
        400,
        "invalid_artifact_content_type",
        "content-type must be application/java-archive, application/x-java-archive or application/octet-stream",
      );
    }
    return normalized === "application/octet-stream"
      ? "application/java-archive"
      : normalized;
  }

  if (
    normalized !== "application/octet-stream" &&
    normalized !== "application/x-msdownload" &&
    normalized !== "application/vnd.microsoft.portable-executable" &&
    normalized !== "application/x-elf" &&
    normalized !== "application/x-mach-binary"
  ) {
    throw new HttpError(
      400,
      "invalid_artifact_content_type",
      "native library content-type must be application/octet-stream, application/x-msdownload, application/vnd.microsoft.portable-executable, application/x-elf or application/x-mach-binary",
    );
  }

  return normalized;
}

function normalizeArtifactKind(value: string | null): DeveloperArtifactKind {
  if (!value) {
    return "java-archive";
  }

  const normalized = value.trim().toLowerCase();
  if (normalized === "java-archive") {
    return "java-archive";
  }
  if (normalized === "native-library") {
    return "native-library";
  }

  throw new HttpError(
    400,
    "invalid_artifact_kind",
    "x-artifact-kind must be java-archive or native-library",
  );
}

function normalizedArtifactExtension(fileName: string): string {
  const lastDot = fileName.lastIndexOf(".");
  if (lastDot <= 0 || lastDot === fileName.length - 1) {
    return "";
  }

  return fileName.slice(lastDot).toLowerCase();
}

function normalizeArtifactContentEncoding(
  value: string | null,
): JavaArtifactStorageEncoding {
  if (!value) {
    return "identity";
  }

  const normalized = value.trim().toLowerCase();
  if (normalized === "identity") {
    return "identity";
  }
  if (normalized === "zstd") {
    return "zstd";
  }

  throw new HttpError(
    400,
    "invalid_artifact_content_encoding",
    "content-encoding must be identity or zstd",
  );
}

function looksLikeJarArchive(prefixBytes: Uint8Array): boolean {
  if (prefixBytes.length < 4) {
    return false;
  }
  return (
    prefixBytes[0] === 0x50 &&
    prefixBytes[1] === 0x4b &&
    ((prefixBytes[2] === 0x03 && prefixBytes[3] === 0x04) ||
      (prefixBytes[2] === 0x05 && prefixBytes[3] === 0x06) ||
      (prefixBytes[2] === 0x07 && prefixBytes[3] === 0x08))
  );
}

function looksLikeZstdFrame(prefixBytes: Uint8Array): boolean {
  if (prefixBytes.length < 4) {
    return false;
  }

  return (
    prefixBytes[0] === 0x28 &&
    prefixBytes[1] === 0xb5 &&
    prefixBytes[2] === 0x2f &&
    prefixBytes[3] === 0xfd
  );
}

function toUint8Array(chunk: unknown): Uint8Array {
  if (chunk instanceof Uint8Array) {
    return chunk;
  }
  if (chunk instanceof ArrayBuffer) {
    return new Uint8Array(chunk);
  }
  if (ArrayBuffer.isView(chunk)) {
    return new Uint8Array(chunk.buffer, chunk.byteOffset, chunk.byteLength);
  }
  throw new HttpError(400, "invalid_artifact_body", "jar upload stream emitted an invalid chunk");
}

function bytesToHex(bytes: Uint8Array): string {
  let hex = "";
  for (const byte of bytes) {
    hex += byte.toString(16).padStart(2, "0");
  }
  return hex;
}

async function hashPassword(password: string): Promise<string> {
  // Workers' PBKDF2 implementation rejects iteration counts above 100_000.
  const iterations = 100_000;
  const salt = crypto.getRandomValues(new Uint8Array(16));
  const key = await crypto.subtle.importKey(
    "raw",
    textEncoder.encode(password),
    "PBKDF2",
    false,
    ["deriveBits"],
  );
  const derivedBits = await crypto.subtle.deriveBits(
    {
      name: "PBKDF2",
      hash: "SHA-256",
      salt,
      iterations,
    },
    key,
    256,
  );

  return JSON.stringify({
    algorithm: "pbkdf2-sha256",
    iterations,
    salt: base64UrlEncodeBytes(salt),
    hash: base64UrlEncodeBytes(new Uint8Array(derivedBits)),
  });
}

async function verifyPassword(password: string, serializedHash: string): Promise<boolean> {
  let parsed: Record<string, unknown>;
  try {
    parsed = JSON.parse(serializedHash) as Record<string, unknown>;
  } catch {
    return false;
  }

  if (
    parsed.algorithm !== "pbkdf2-sha256" ||
    typeof parsed.iterations !== "number" ||
    typeof parsed.salt !== "string" ||
    typeof parsed.hash !== "string"
  ) {
    return false;
  }

  const key = await crypto.subtle.importKey(
    "raw",
    textEncoder.encode(password),
    "PBKDF2",
    false,
    ["deriveBits"],
  );
  const derivedBits = await crypto.subtle.deriveBits(
    {
      name: "PBKDF2",
      hash: "SHA-256",
      salt: base64UrlDecodeToBytes(parsed.salt),
      iterations: parsed.iterations,
    },
    key,
    256,
  );

  return timingSafeEqual(
    new Uint8Array(derivedBits),
    base64UrlDecodeToBytes(parsed.hash),
  );
}

async function signJwt(claims: JwtClaims, secret: string): Promise<string> {
  const header = {
    alg: "HS256",
    typ: "JWT",
  };
  const encodedHeader = base64UrlEncodeJson(header);
  const encodedPayload = base64UrlEncodeJson(claims);
  const signingInput = `${encodedHeader}.${encodedPayload}`;
  const key = await importHmacKey(secret, ["sign"]);
  const signature = await crypto.subtle.sign(
    "HMAC",
    key,
    textEncoder.encode(signingInput),
  );

  return `${signingInput}.${base64UrlEncodeBytes(new Uint8Array(signature))}`;
}

async function verifyJwt(
  token: string,
  secret: string,
  expectedIssuer: string,
): Promise<JwtClaims> {
  const parts = token.split(".");
  if (parts.length !== 3) {
    throw new HttpError(401, "invalid_token", "token format is invalid");
  }

  let header: Record<string, unknown>;
  let payload: JwtClaims;
  try {
    header = JSON.parse(base64UrlDecodeToText(parts[0])) as Record<string, unknown>;
    payload = JSON.parse(base64UrlDecodeToText(parts[1])) as JwtClaims;
  } catch {
    throw new HttpError(401, "invalid_token", "token payload is invalid");
  }

  if (header.alg !== "HS256" || header.typ !== "JWT") {
    throw new HttpError(401, "invalid_token", "token header is invalid");
  }

  const key = await importHmacKey(secret, ["verify"]);
  const valid = await crypto.subtle.verify(
    "HMAC",
    key,
    base64UrlDecodeToBytes(parts[2]),
    textEncoder.encode(`${parts[0]}.${parts[1]}`),
  );

  if (!valid) {
    throw new HttpError(401, "invalid_token", "token signature is invalid");
  }

  const now = currentUnixTimestamp();
  if (payload.iss !== expectedIssuer || payload.exp <= now) {
    throw new HttpError(401, "invalid_token", "token is expired or has invalid issuer");
  }

  return payload;
}

async function importHmacKey(secret: string, usages: KeyUsage[]): Promise<CryptoKey> {
  return crypto.subtle.importKey(
    "raw",
    textEncoder.encode(secret),
    { name: "HMAC", hash: "SHA-256" },
    false,
    usages,
  );
}

function base64UrlEncodeJson(value: unknown): string {
  return base64UrlEncodeBytes(textEncoder.encode(JSON.stringify(value)));
}

function base64UrlEncodeBytes(value: Uint8Array): string {
  let binary = "";
  for (const byte of value) {
    binary += String.fromCharCode(byte);
  }
  return btoa(binary).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/g, "");
}

function base64UrlDecodeToText(value: string): string {
  return textDecoder.decode(base64UrlDecodeToBytes(value));
}

function base64UrlDecodeToBytes(value: string): Uint8Array {
  const normalized = value.replace(/-/g, "+").replace(/_/g, "/");
  const padded = normalized + "=".repeat((4 - (normalized.length % 4 || 4)) % 4);
  const binary = atob(padded);
  const bytes = new Uint8Array(binary.length);
  for (let index = 0; index < binary.length; index += 1) {
    bytes[index] = binary.charCodeAt(index);
  }
  return bytes;
}

function timingSafeEqual(left: Uint8Array, right: Uint8Array): boolean {
  if (left.length !== right.length) {
    return false;
  }
  let result = 0;
  for (let index = 0; index < left.length; index += 1) {
    result |= left[index] ^ right[index];
  }
  return result === 0;
}

function getLastInsertId(
  result: { meta?: { last_row_id?: number } },
  label: string,
): number {
  const lastRowId = result.meta?.last_row_id;
  if (typeof lastRowId !== "number") {
    throw new HttpError(500, "insert_failed", `failed to resolve inserted ${label} id`);
  }
  return lastRowId;
}

function normalizePath(path: string): string {
  if (path === "/") {
    return path;
  }
  return path.replace(/\/+$/g, "");
}

function matchPathId(path: string, prefix: string): number | null {
  if (!path.startsWith(prefix)) {
    return null;
  }
  const remainder = path.slice(prefix.length);
  if (!/^\d+$/.test(remainder)) {
    return null;
  }
  return Number(remainder);
}

function matchPathIdWithSuffix(
  path: string,
  prefix: string,
  suffix: string,
): number | null {
  if (!path.startsWith(prefix) || !path.endsWith(suffix)) {
    return null;
  }

  const remainder = path.slice(prefix.length, path.length - suffix.length);
  if (!/^\d+$/.test(remainder)) {
    return null;
  }

  return Number(remainder);
}

function parseIntOrDefault(value: string | undefined, fallback: number): number {
  if (!value) {
    return fallback;
  }
  const parsed = Number.parseInt(value, 10);
  return Number.isFinite(parsed) ? parsed : fallback;
}

function currentUnixTimestamp(): number {
  return Math.floor(Date.now() / 1000);
}

function assertJwtSecretConfigured(env: Env): void {
  if (
    !env.JWT_SECRET ||
    env.JWT_SECRET.length < 16 ||
    env.JWT_SECRET === "replace-me-via-secret-or-dev-vars"
  ) {
    throw new HttpError(
      500,
      "jwt_secret_not_configured",
      "JWT_SECRET is missing or still using the placeholder value",
    );
  }
}

function jsonResponse(payload: unknown, status = 200): Response {
  return new Response(JSON.stringify(payload), {
    status,
    headers: {
      "content-type": "application/json; charset=utf-8",
      ...corsHeaders,
    },
  });
}

function handleError(error: unknown): Response {
  if (error instanceof HttpError) {
    return jsonResponse(
      {
        error: {
          code: error.code,
          message: error.message,
        },
      },
      error.status,
    );
  }

  const message = error instanceof Error ? error.message : "unknown error";
  return jsonResponse(
    {
      error: {
        code: "internal_error",
        message,
      },
    },
    500,
  );
}

const textEncoder = new TextEncoder();
const textDecoder = new TextDecoder();
const REPORTS_CACHE_TTL_SECONDS = 300;
const MAX_CLASSPATH_ARTIFACTS = 128;
const MAX_NATIVE_ARTIFACTS = 128;
const MAX_JAVA_ARTIFACT_BYTES = 500 * 1024 * 1024;
const MAX_COMPRESSED_JAVA_ARTIFACT_BYTES = 550 * 1024 * 1024;

interface RuntimeReportListItem {
  id: number;
  name: string;
  notes: string | null;
  created_at: number;
  updated_at: number;
  jvm_path: string | null;
  generated_class_count: number;
}

interface RuntimeReportDetail {
  id: number;
  name: string;
  notes: string | null;
  created_at: number;
  updated_at: number;
  report: Record<string, unknown>;
}

interface JavaArtifactUploadRequest {
  artifactKind: DeveloperArtifactKind;
  fileName: string;
  sha256Hex: string;
  sizeBytes: number;
  compressedSha256Hex: string | null;
  compressedSizeBytes: number | null;
  contentType: string;
  contentEncoding: JavaArtifactStorageEncoding;
}

type DeveloperArtifactKind = "java-archive" | "native-library";

type JavaArtifactStorageEncoding = "identity" | "zstd";

interface InspectedUploadBody {
  sha256Hex: string;
  sizeBytes: number;
  prefixBytes: Uint8Array;
}

interface JavaArtifactResponse {
  id: number;
  sha256: string;
  size_bytes: number;
  content_type: string;
  file_name: string;
  artifact_kind: DeveloperArtifactKind;
  storage_encoding: JavaArtifactStorageEncoding;
  stored_size_bytes: number;
  created_at: number;
  updated_at: number;
}

interface JavaArtifactResolveRequestItem {
  fileName: string;
  sha256Hex: string;
  sizeBytes: number;
  artifactKind: DeveloperArtifactKind;
}

interface JavaArtifactResolveResponseItem {
  file_name: string;
  sha256: string;
  size_bytes: number;
  artifact_kind: DeveloperArtifactKind;
  upload_required: boolean;
  deduplicated: boolean;
  artifact: JavaArtifactResponse | null;
}

interface JavaApplicationSummary {
  id: number;
  name: string;
  main_class: string;
  created_at: number;
  updated_at: number;
  entry_artifact: {
    artifact_id: number;
    file_name: string;
    sha256: string;
    size_bytes: number;
    content_type: string;
  };
  classpath_count: number;
  native_count: number;
}

interface JavaApplicationDetail extends JavaApplicationSummary {
  classpath: Array<{
    artifact_id: number;
    file_name: string;
    position: number;
    sha256: string;
    size_bytes: number;
    content_type: string;
  }>;
  native: Array<{
    artifact_id: number;
    file_name: string;
    position: number;
    sha256: string;
    size_bytes: number;
    content_type: string;
  }>;
}
