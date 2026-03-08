import type { InventoryData, SaveApplicationPayload } from '$lib/types/domain';

function parseJsonSafe(value: string): unknown {
  if (!value) {
    return null;
  }

  try {
    return JSON.parse(value);
  } catch {
    return null;
  }
}

function extractBackendMessage(status: number, payload: unknown, rawText: string): string {
  if (
    payload &&
    typeof payload === 'object' &&
    'error' in payload &&
    payload.error &&
    typeof payload.error === 'object' &&
    'message' in payload.error
  ) {
    return `请求失败 ${status}: ${String(payload.error.message)}`;
  }

  const trimmed = rawText.trim();
  if (trimmed) {
    return `请求失败 ${status}: ${trimmed}`;
  }

  return `请求失败 ${status}`;
}

function buildHeaders(tokenType: string, token: string, includeJson: boolean): HeadersInit {
  const headers: Record<string, string> = {
    Authorization: `${tokenType} ${token}`,
  };

  if (includeJson) {
    headers['Content-Type'] = 'application/json';
  }

  return headers;
}

export async function apiJson<T>(
  backendUrl: string,
  tokenType: string,
  token: string,
  path: string,
  options: { method?: string; body?: unknown } = {},
): Promise<T> {
  const response = await fetch(`${backendUrl}${path}`, {
    method: options.method ?? 'GET',
    headers: buildHeaders(tokenType, token, options.body !== undefined),
    body: options.body === undefined ? undefined : JSON.stringify(options.body),
  });

  const text = await response.text();
  const payload = parseJsonSafe(text);

  if (!response.ok) {
    throw new Error(extractBackendMessage(response.status, payload, text));
  }

  return payload as T;
}

export async function fetchInventory(
  backendUrl: string,
  tokenType: string,
  token: string,
): Promise<InventoryData> {
  const [artifacts, applications] = await Promise.all([
    apiJson<InventoryData['artifacts']>(backendUrl, tokenType, token, '/api/developer/java-artifacts'),
    apiJson<InventoryData['applications']>(backendUrl, tokenType, token, '/api/developer/java-applications'),
  ]);

  return {
    artifacts: Array.isArray(artifacts) ? artifacts : [],
    applications: Array.isArray(applications) ? applications : [],
  };
}

export async function saveApplication(
  backendUrl: string,
  tokenType: string,
  token: string,
  payload: SaveApplicationPayload,
): Promise<{ name: string; entry_artifact: { artifact_id: number } }> {
  return apiJson(backendUrl, tokenType, token, '/api/developer/java-applications', {
    method: 'POST',
    body: payload,
  });
}
