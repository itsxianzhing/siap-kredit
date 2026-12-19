import type {
  ApplicationDetail,
  ChatRequest,
  ChatResponse,
  DecisionRequest,
  DecisionResponse,
  HealthResponse,
  ListResponse,
  MemoResponse,
  MessagesResponse,
  MonitoringResponse,
  PatchMemoRequest,
  PatchMemoResponse,
  SimpleResponse,
  SubmitResponse,
} from './types';

export class ApiError extends Error {
  status: number;

  constructor(message: string, status: number) {
    super(message);
    this.name = 'ApiError';
    this.status = status;
  }
}

function friendlyStatusMessage(status: number): string {
  if (status === 404) return 'Data yang dicari tidak ditemukan.';
  if (status === 409) return 'Permintaan ini bentrok dengan status data saat ini.';
  if (status >= 500) return 'Terjadi kendala di server. Silakan coba beberapa saat lagi.';
  return 'Permintaan tidak dapat diproses. Silakan coba lagi.';
}

/** Extracts a human-friendly Indonesian message from any thrown value. */
export function errorMessage(error: unknown): string {
  if (error instanceof ApiError) return error.message;
  if (error instanceof Error && error.message) return error.message;
  return 'Terjadi kesalahan yang tidak terduga. Silakan coba lagi.';
}

async function request<T>(path: string, init?: RequestInit): Promise<T> {
  let response: Response;
  try {
    response = await fetch(path, {
      ...init,
      headers: {
        Accept: 'application/json',
        ...(init?.body ? { 'Content-Type': 'application/json' } : {}),
        ...(init?.headers ?? {}),
      },
    });
  } catch {
    throw new ApiError(
      'Tidak dapat terhubung ke server. Pastikan server SiapKredit sedang berjalan, lalu coba lagi.',
      0,
    );
  }

  const raw = await response.text();
  let data: unknown = null;
  if (raw) {
    try {
      data = JSON.parse(raw);
    } catch {
      data = null;
    }
  }

  if (!response.ok) {
    const fromServer =
      data && typeof data === 'object' && 'error' in data && typeof (data as { error: unknown }).error === 'string'
        ? (data as { error: string }).error
        : null;
    throw new ApiError(fromServer ?? friendlyStatusMessage(response.status), response.status);
  }

  return data as T;
}

function postJson<T>(path: string, body?: unknown): Promise<T> {
  return request<T>(path, {
    method: 'POST',
    body: body === undefined ? JSON.stringify({}) : JSON.stringify(body),
  });
}

export const api = {
  health: () => request<HealthResponse>('/api/health'),

  listApplications: () => request<ListResponse>('/api/applications'),

  getApplication: (id: string) => request<ApplicationDetail>(`/api/applications/${id}`),

  getMessages: (applicantId: string) =>
    request<MessagesResponse>(`/api/applicants/${applicantId}/messages`),

  sendChat: (payload: ChatRequest) => postJson<ChatResponse>('/api/chat', payload),

  submitApplication: (id: string) => postJson<SubmitResponse>(`/api/applications/${id}/submit`),

  analyzeApplication: (id: string) => postJson<ApplicationDetail>(`/api/applications/${id}/analyze`),

  generateMemo: (id: string) => postJson<MemoResponse>(`/api/applications/${id}/memo`),

  patchMemo: (id: string, payload: PatchMemoRequest) =>
    request<PatchMemoResponse>(`/api/applications/${id}/memo`, {
      method: 'PATCH',
      body: JSON.stringify(payload),
    }),

  decideApplication: (id: string, payload: DecisionRequest) =>
    postJson<DecisionResponse>(`/api/applications/${id}/decision`, payload),

  monitorDemo: (id: string) => postJson<MonitoringResponse>(`/api/applications/${id}/monitor-demo`),

  resetDemo: () => postJson<SimpleResponse>('/api/demo/reset'),
};
