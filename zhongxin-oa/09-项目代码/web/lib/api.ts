'use client';

import { useEffect, useState } from 'react';

export const apiRoot = '/api/v1';

export class ApiError extends Error {
  constructor(public status: number, detail: string) {
    super(detail);
  }
}

export async function api<T>(path: string, method = 'GET', data?: unknown, signal?: AbortSignal): Promise<T> {
  const multipart = data instanceof FormData;
  const response = await fetch(apiRoot + path, {
    method, credentials: 'same-origin', cache: 'no-store', signal,
    headers: multipart || data === undefined ? undefined : { 'Content-Type': 'application/json' },
    body: multipart ? data : data === undefined ? undefined : JSON.stringify(data)
  });
  const payload = await response.json().catch(() => null);
  if (!response.ok) throw new ApiError(response.status, payload?.error || (response.status === 401 ? '请先登录' : '请求失败，请重试'));
  return payload as T;
}

export function customerPath(id: string, resource: string) {
  return '/customers/' + encodeURIComponent(id) + resource;
}

export function useResource<T>(path: string | undefined) {
  const [revision, setRevision] = useState(0);
  const [result, setResult] = useState<{ path: string; data?: T; error?: string }>({ path: '' });

  useEffect(() => {
    if (!path) return;
    const controller = new AbortController();
    api<T>(path, 'GET', undefined, controller.signal).then(
      data => { if (!controller.signal.aborted) setResult({ path, data }); },
      error => { if (!controller.signal.aborted) setResult({ path, error: error.message }); }
    );
    return () => controller.abort();
  }, [path, revision]);

  const current = result.path === path ? result : undefined;
  return { data: current?.data, error: current?.error, loading: Boolean(path && !current), refresh: () => setRevision(value => value + 1) };
}

export function useList<T>(path: string | undefined) {
  const resource = useResource<{ items: T[] }>(path);
  return { ...resource, items: resource.data?.items ?? [] };
}

export async function upload(path: string, file: File) {
  const data = new FormData();
  data.append('file', file);
  return api<{ id: string; name: string; url: string }>(path, 'POST', data);
}

export function fileUrl(path: string, id: string) {
  return apiRoot + path + '/' + encodeURIComponent(id);
}

export function errorMessage(error: unknown) {
  return error instanceof Error ? error.message : '请求失败，请重试';
}
