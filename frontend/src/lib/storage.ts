export const CHAT_APPLICANT_KEY = 'siapkredit.chat_applicant';

function safeStorage(): Storage | null {
  try {
    return window.localStorage;
  } catch {
    return null;
  }
}

export function getStoredChatApplicant(): string | null {
  try {
    return safeStorage()?.getItem(CHAT_APPLICANT_KEY) ?? null;
  } catch {
    return null;
  }
}

export function setStoredChatApplicant(id: string): void {
  try {
    safeStorage()?.setItem(CHAT_APPLICANT_KEY, id);
  } catch {
    // Storage can be unavailable (private mode / blocked cookies); selection still works in memory.
  }
}

export function clearStoredChatApplicant(): void {
  try {
    safeStorage()?.removeItem(CHAT_APPLICANT_KEY);
  } catch {
    // Ignore storage errors.
  }
}
