import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { ApiError, API_BASE_URL, request, setTokenGetter, setUnauthorizedHandler } from './client';

function jsonResponse(status: number, body: unknown): Response {
  return new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } });
}

describe('api client', () => {
  const fetchMock = vi.fn();

  beforeEach(() => {
    vi.stubGlobal('fetch', fetchMock);
    fetchMock.mockReset();
    setTokenGetter(() => 'abc.def.ghi');
  });

  afterEach(() => {
    vi.unstubAllGlobals();
    setTokenGetter(() => null);
    setUnauthorizedHandler(null);
  });

  it('defaults the base URL to localhost:8080', () => {
    expect(API_BASE_URL).toBe('http://localhost:8080');
  });

  it('attaches the bearer token and JSON body', async () => {
    fetchMock.mockResolvedValue(jsonResponse(201, { id: 't1' }));
    const out = await request<{ id: string }>('/tasks', { method: 'POST', body: { title: 'x' } });

    expect(out).toEqual({ id: 't1' });
    const [url, init] = fetchMock.mock.calls[0] as [string, RequestInit];
    expect(url).toBe('http://localhost:8080/tasks');
    expect(init.method).toBe('POST');
    const headers = init.headers as Record<string, string>;
    expect(headers.Authorization).toBe('Bearer abc.def.ghi');
    expect(headers['Content-Type']).toBe('application/json');
    expect(init.body).toBe(JSON.stringify({ title: 'x' }));
  });

  it('does not attach a token for public calls and builds query strings', async () => {
    fetchMock.mockResolvedValue(jsonResponse(200, { code: '123456' }));
    await request('/dev/email-logs/latest', { auth: false, query: { email: 'a@b.com' } });
    const [url, init] = fetchMock.mock.calls[0] as [string, RequestInit];
    expect(url).toBe('http://localhost:8080/dev/email-logs/latest?email=a%40b.com');
    expect((init.headers as Record<string, string>).Authorization).toBeUndefined();
  });

  it('converts error JSON into a typed ApiError', async () => {
    fetchMock.mockResolvedValue(
      jsonResponse(403, { error: { code: 'forbidden', message: 'Only admins can create tasks' } }),
    );
    const err = await request('/tasks', { method: 'POST', body: { title: 'x' } }).catch((e: unknown) => e);
    expect(err).toBeInstanceOf(ApiError);
    expect(err).toMatchObject({ status: 403, code: 'forbidden', message: 'Only admins can create tasks' });
  });

  it('falls back to a generic ApiError for non-JSON errors', async () => {
    fetchMock.mockResolvedValue(new Response('oops', { status: 500 }));
    await expect(request('/tasks')).rejects.toMatchObject({ status: 500, code: 'internal_error' });
  });

  it('maps network failures to status 0', async () => {
    fetchMock.mockRejectedValue(new TypeError('Failed to fetch'));
    await expect(request('/tasks')).rejects.toMatchObject({ status: 0, code: 'network_error' });
  });

  it('calls the unauthorized handler on 401 from a protected call only', async () => {
    const onUnauthorized = vi.fn();
    setUnauthorizedHandler(onUnauthorized);
    const body = { error: { code: 'unauthorized', message: 'Invalid token' } };

    fetchMock.mockResolvedValueOnce(jsonResponse(401, body));
    await expect(request('/tasks/view-my-tasks')).rejects.toMatchObject({ status: 401 });
    expect(onUnauthorized).toHaveBeenCalledTimes(1);

    fetchMock.mockResolvedValueOnce(jsonResponse(401, body));
    await expect(request('/auth/verify-2fa', { method: 'POST', auth: false, body: {} })).rejects.toMatchObject({
      status: 401,
    });
    expect(onUnauthorized).toHaveBeenCalledTimes(1);
  });
});
