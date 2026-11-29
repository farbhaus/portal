<script lang="ts">
  import { invalidateAll } from "$app/navigation";
  import { ConfirmButton, Icon, type IconName } from "$lib/components";
  import { timeAgo, whenFull } from "$lib/links";
  import { errorDetail, toast } from "$lib/toast.svelte";
  import type { Lane, Machine } from "./+page";

  let { data } = $props();
  const machines = $derived(data.machines as Machine[]);
  const online = $derived(machines.filter((m) => m.online).length);

  // Refresh every 15 s while the tab is visible.
  let now = $state(Date.now());
  $effect(() => {
    const t = setInterval(() => {
      now = Date.now();
      if (!document.hidden) void invalidateAll();
    }, 15_000);
    return () => clearInterval(t);
  });

  /** "macos-aarch64" → "macOS · Apple silicon", "windows-x86_64" → "Windows · x64". */
  function platformLabel(p: string): string {
    const [os = "", arch = ""] = p.split("-", 2);
    const osName = ({ macos: "macOS", windows: "Windows", linux: "Linux" } as Record<string, string>)[os] ?? os;
    const mac = os === "macos";
    const archName =
      ({ aarch64: mac ? "Apple silicon" : "ARM64", x86_64: mac ? "Intel" : "x64" } as Record<string, string>)[arch] ?? arch;
    return [osName, archName].filter(Boolean).join(" · ") || "Unknown platform";
  }

  const DIRECTIONS: Record<string, { label: string; icon: IconName }> = {
    download: { label: "Imports", icon: "down" },
    upload: { label: "Exports", icon: "up" },
    mirror: { label: "Mirror", icon: "sync" },
  };
  const direction = (d: string) => DIRECTIONS[d] ?? { label: d || "Folder", icon: "folder" as IconName };

  /** Lanes grouped by project folder, in the order FioTransfer sent them. */
  function byProject(lanes: Lane[]): [string, Lane[]][] {
    const groups = new Map<string, Lane[]>();
    for (const l of lanes) groups.set(l.project, [...(groups.get(l.project) ?? []), l]);
    return [...groups];
  }

  async function forget(m: Machine) {
    const res = await fetch(`/api/live-work/clients/${m.client_id}`, { method: "DELETE" });
    if (!res.ok && res.status !== 404) return toast(await errorDetail(res, "Could not forget that machine"), { kind: "error" });
    toast(`Removed ${m.name || "machine"}`);
    await invalidateAll();
  }
</script>

<div class="mx-auto max-w-5xl space-y-4 text-[13px]">
  <div class="flex flex-wrap items-end gap-x-3 gap-y-1">
    <h1 class="text-xl font-semibold tracking-tight">Sync</h1>
    {#if machines.length}
      <span class="pb-0.5 text-muted">
        <span class="tnum">{online}</span> online · <span class="tnum">{machines.length}</span> machine{machines.length === 1 ? "" : "s"}
      </span>
    {/if}
  </div>

  {#if data.failed}
    <p class="rounded-md bg-danger/10 px-3 py-2 text-danger">Could not load machines.</p>
  {:else if !machines.length}
    <div class="rounded-xl border border-border bg-surface px-6 py-14 text-center">
      <div class="mx-auto mb-3 grid h-11 w-11 place-items-center rounded-xl border border-border bg-bg text-faint"><Icon name="sync" size={22} /></div>
      <div class="text-sm font-medium text-text">No machines</div>
      <p class="mx-auto mt-1 max-w-md text-muted">Connect FioTransfer in its <span class="text-body">Settings → Portal</span>.</p>
    </div>
  {/if}

  {#each machines as m (m.client_id)}
    <section class="overflow-hidden rounded-xl border border-border bg-surface" aria-label={m.name || "Unnamed machine"}>
      <div class="flex flex-wrap items-center gap-x-3 gap-y-1 px-4 py-3">
        {#if m.online}
          <span class="live-dot !bg-success !shadow-[0_0_0_3px_rgb(52_211_153/0.15)]" title="Online"></span>
        {:else}
          <span class="h-[7px] w-[7px] flex-none rounded-full bg-faint" title="Offline"></span>
        {/if}
        <span class="truncate text-sm font-semibold text-text">{m.name || "Unnamed machine"}</span>
        <span class="text-muted">{platformLabel(m.platform)}</span>
        {#if m.app_version}<span class="rounded bg-surface-3 px-1.5 py-0.5 font-mono text-[11px] text-body">FioTransfer {m.app_version}</span>{/if}
        <span class="flex-1"></span>
        <span class="text-xs {m.online ? 'text-success' : 'text-faint'}" title={whenFull(m.last_seen_at)}>
          {m.online ? "Online" : `Last seen ${timeAgo(m.last_seen_at, now)}`}
        </span>
        <ConfirmButton label="Remove" confirmLabel="Remove?" icon="trash" onconfirm={() => forget(m)} />
      </div>

      {#if m.lanes.length}
        <div class="border-t border-border">
          {#each byProject(m.lanes) as [project, lanes] (project)}
            <div class="flex items-center gap-2 px-4 pt-3 pb-1 font-medium text-text">
              <span class="text-accent"><Icon name="project" /></span>{project || "—"}
            </div>
            {#each lanes as l (`${l.path}|${l.direction}`)}
              {@const d = direction(l.direction)}
              <div class="grid grid-cols-[minmax(0,1fr)_auto] items-center gap-x-4 gap-y-0.5 px-4 py-1.5 pl-10 md:grid-cols-[150px_minmax(0,1fr)_minmax(0,1.4fr)]">
                <span class="inline-flex items-center gap-1.5 text-body">
                  <span class="text-faint"><Icon name={d.icon} size={14} /></span>{d.label}
                  <span class="truncate font-mono text-[11.5px] text-faint">{l.local}</span>
                </span>
                <span class="truncate text-right md:text-left">
                  {#if l.link}
                    <a href="/{l.link.kind === 'download' ? 'download' : 'upload'}-links/{l.link.id}" class="text-body hover:text-accent-hover hover:underline">{l.link.name || "Untitled link"}</a>
                    {#if l.link.state !== "ok"}<span class="ml-1 text-xs text-faint">{l.link.state}</span>{/if}
                  {:else}
                    <span class="text-faint">Deleted link</span>
                  {/if}
                </span>
                <span class="col-span-2 truncate font-mono text-[11.5px] text-faint md:col-span-1" title={l.path}>{l.path}</span>
              </div>
            {/each}
          {/each}
          <div class="h-2"></div>
        </div>
      {:else}
        <p class="border-t border-border px-4 py-3 text-faint">No synced folders.</p>
      {/if}
    </section>
  {/each}
</div>
