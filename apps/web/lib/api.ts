import type { SearchState } from "./search";

export const apiBase = () =>
  process.env.API_URL ||
  process.env.NEXT_PUBLIC_API_URL ||
  "http://localhost:8080";

export class KitNotFoundError extends Error {
  override name = "KitNotFoundError";
}

export interface Kit {
  id: number;
  name: string;
  name_en: string | null;
  product_code: string;
  brand: string;
  series: string;
  grade: string | null;
  is_gunpla: boolean;
  release_date: string | null;
  image_url: string;
  pdf_url: string | null;
  page_count: number | null;
  crawled_at: string;
  has_manual: boolean;
  step_count: number;
}

export interface KitList {
  items: Kit[];
  total: number;
  page: number;
  per_page: number;
  fuzzy: boolean;
}

export interface BuildBox {
  x: number;
  y: number;
  w: number;
  h: number;
}

export interface BuildStep {
  seq: number;
  step_no: number;
  page_no: number;
  image_url: string;
  width: number;
  height: number;
  boxes: BuildBox[];
}

export interface BuildPage {
  image_url: string;
  width: number;
  height: number;
}

export interface Build {
  kit: Kit;
  steps: BuildStep[];
  pages: Record<string, BuildPage>;
}

export function displayTitle(kit: Kit): string {
  return kit.name_en ?? kit.name;
}

export async function fetchKit(id: number): Promise<Kit> {
  const response = await fetch(`${apiBase()}/api/v1/kits/${id}`);
  if (response.status === 404) {
    throw new KitNotFoundError();
  }
  if (!response.ok) {
    throw new Error(`Failed to fetch kit ${id}`);
  }
  return (await response.json()) as Kit;
}

export async function fetchBuild(id: number): Promise<Build | null> {
  const response = await fetch(`${apiBase()}/api/v1/kits/${id}/build`);
  if (response.status === 404) {
    return null;
  }
  if (!response.ok) {
    throw new Error(`Failed to fetch build for kit ${id}`);
  }
  return (await response.json()) as Build;
}

export async function searchKits(
  s: SearchState,
  page: number,
  signal?: AbortSignal,
): Promise<KitList> {
  const params = new URLSearchParams();
  if (s.q !== "") {
    params.set("q", s.q);
  }
  if (s.grade !== null) {
    params.set("grade", s.grade);
  }
  if (s.manual) {
    params.set("manual", "1");
  }
  params.set("page", String(page));
  const response = await fetch(`${apiBase()}/api/v1/kits?${params}`, {
    signal,
  });
  if (!response.ok) {
    throw new Error("Failed to search kits");
  }
  return (await response.json()) as KitList;
}

export async function fetchKitsByIds(ids: number[]): Promise<Kit[]> {
  if (ids.length === 0) {
    return [];
  }
  const slice = ids.slice(0, 50);
  const params = new URLSearchParams({
    ids: slice.map(String).join(","),
  });
  const response = await fetch(`${apiBase()}/api/v1/kits?${params}`);
  if (!response.ok) {
    throw new Error("Failed to fetch kits by ids");
  }
  const data = (await response.json()) as KitList;
  return data.items;
}