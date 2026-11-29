import { error } from "@sveltejs/kit";
import type { PageLoad } from "./$types";

/** The page is turned off: it answers 404. Set to true (and re-add the nav link) to bring it back. */
const ENABLED = false;

/** One folder a FioTransfer machine keeps in step for a Portal link. */
export type Lane = {
  link_id: string;
  project: string;
  local: string;
  direction: "download" | "upload" | "mirror" | string;
  folder_id: string;
  path: string;
  /** The Portal link the lane is for; null when that link has been deleted. */
  link: { id: string; kind: string; name: string | null; state: string } | null;
};

export type Machine = {
  client_id: string;
  name: string;
  app_version: string;
  platform: string;
  online: boolean;
  lanes: Lane[];
  first_seen_at: string;
  last_seen_at: string;
};

export const load: PageLoad = async ({ fetch }) => {
  if (!ENABLED) error(404, "Not found");
  const res = await fetch("/api/live-work/clients");
  const machines: Machine[] = res.ok ? await res.json() : [];
  return { machines, failed: !res.ok };
};
