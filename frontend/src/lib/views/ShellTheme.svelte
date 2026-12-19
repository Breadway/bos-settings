<script lang="ts">
	import { onMount } from "svelte";
	import {recordChange} from "$lib/changes.svelte";
	import { invoke } from "@tauri-apps/api/core";
	import { listen } from "@tauri-apps/api/event";
	import ViewScaffold from "$lib/components/ViewScaffold.svelte";
	import Group from "$lib/components/Group.svelte";
	import Hint from "$lib/components/Hint.svelte";
	import { previewStyle, type PreviewTokens } from "$lib/themePreview";

	interface ShellThemeInfo {
		id: string;
		name: string;
		source: string; // "builtin" | "system" | "user"
		// Null only when the declaration or its palette roles cannot resolve.
		preview: PreviewTokens | null;
	}

	let themes = $state<ShellThemeInfo[]>([]);
	let active = $state<string>("");
	let loaded = $state(false);
	let busy = $state(false);
	let status = $state("");
	// Set once the user switches, so the restart prompt gains emphasis.
	// breadbar/breadbox don't hot-reload a shell-theme change today; it
	// takes effect when they restart or on the next login.
	let switched = $state(false);

	onMount(() => {
		let mounted = true;
		let revision = 0;
		async function refreshPreviews() {
			const request = ++revision;
			const next = await invoke<ShellThemeInfo[]>("list_shell_themes");
			if (mounted && request === revision) themes = next;
		}
		const subscription = listen("theme-changed", () => {
			void refreshPreviews().catch(console.error);
		});
		void (async () => {
			await subscription;
			if (!mounted) return;
			const [selected] = await Promise.all([
				invoke<string>("get_active_shell_theme"),
				refreshPreviews(),
			]);
			if (mounted) {
				active = selected;
				loaded = true;
			}
		})().catch(console.error);
		return () => {
			mounted = false;
			void subscription.then((unlisten) => unlisten()).catch(console.error);
		};
	});

	async function select(id: string) {
		if (id === active || busy) return;
		const prev = active;
		active = id;
		busy = true;
		status = "Applying…";
		try {
			await recordChange(`Shell style: ${themes.find(t=>t.id===id)?.name ?? id}`,()=>invoke<void>("set_active_shell_theme", { id }),async()=>{await invoke("set_active_shell_theme",{id:prev});active=prev;});
			switched = true;
			status = "Applied";
			setTimeout(() => (status = ""), 3000);
		} catch (e) {
			active = prev;
			status = `${e}`;
		} finally {
			busy = false;
		}
	}

	async function restart() {
		busy = true;
		status = "Restarting…";
		try {
			await invoke("restart_shell_apps");
			switched = false;
			status = "Restarted";
			setTimeout(() => (status = ""), 3000);
		} catch (e) {
			status = `${e}`;
		} finally {
			busy = false;
		}
	}
</script>

<ViewScaffold
	title="Shell theme"
	lede="The layout and motion style for the bar and launcher. Colors come from the wallpaper."
>
	<Group title="Theme" wide>
		{#if !loaded}
			<Hint text="Loading…" />
		{:else}
			<div class="cards">
				{#each themes as t (t.id)}
					<button
						type="button"
						class="card"
						class:on={active === t.id}
						disabled={busy}
						onclick={() => select(t.id)}
					>
						{#if t.preview}
							<span class="preview token" style={previewStyle(t.preview)} aria-hidden="true">
								<i class="mini-bar" class:vertical={t.preview.vertical} class:segmented={t.preview.bar_border === "segmented"} class:bottom-line={t.preview.bar_border === "bottom"}>
									<i class="bar-group workspaces"><i class="chip current"></i><i class="chip"></i><i class="chip"></i></i>
									<i class="bar-group time"><i class="tick"></i><i class="tick"></i></i>
									<i class="bar-group status-dots"><i class="chip"></i><i class="chip"></i><i class="chip"></i></i>
								</i>
								<i class="mini-panel" class:stage={t.preview.stage}>
									<i class="mini-search"><i class="magnifier"></i><i class="query"></i><i class="keycap"></i></i>
									{#if t.preview.launcher_rule !== "none"}
										<i class="search-rule" class:gradient={t.preview.launcher_rule === "gradient"}></i>
									{/if}
									{#each [0, 1, 2] as row (row)}
										<i class="mini-row" class:selected={row === 0}>
											<i class="mini-icon"></i>
											<i class="mini-text" style:width={`${[55, 42, 48][row]}%`}><i></i><i></i></i>
											{#if row === 0 && t.preview.stage}<i class="row-key"></i>{/if}
										</i>
									{/each}
								</i>
							</span>
						{:else}
							<span class="preview fallback" aria-hidden="true"><i></i><i></i></span>
						{/if}
						<span class="meta">
							<span class="name">{t.name}</span>
							<span class="sub">
								{#if t.source !== "builtin"}Custom theme{/if}
							</span>
						</span>
					</button>
				{/each}
			</div>
			<div class="foot">
				<span class="status">{status || (switched ? "The bar has switched. The launcher changes the next time you open it." : "")}</span>
				<button class="btn small ghost" disabled={busy} onclick={restart} title="If something looks stuck after a change">Restart bar and launcher</button>
			</div>
		{/if}
	</Group>

</ViewScaffold>

<style>
	.preview {
		position: relative;
		display: block;
		width: 100%;
		height: 116px;
		border-radius: 8px;
		overflow: hidden;
	}
	.token {
		background:
			linear-gradient(150deg, var(--tp-halo), transparent 75%),
			linear-gradient(165deg, var(--tp-glass), var(--tp-wash)), var(--bg);
	}
	.mini-bar {
		position: absolute;
		left: var(--tp-bar-x); top: var(--tp-bar-y);
		width: var(--tp-bar-width); height: var(--tp-bar-height);
		transform: translate(var(--tp-bar-shift));
		display: flex; align-items: center; justify-content: space-between;
		padding: 0 7px;
		border: 1px solid var(--tp-bar-border);
		border-radius: var(--tp-bar-radius);
		background: var(--tp-bar-bg);
	}
	.mini-bar.bottom-line { border-width: 0 0 1px; }
	.mini-bar.segmented { padding: 0; border: 0; background: transparent; }
	.mini-bar.segmented .bar-group {
		padding: 3px 5px;
		background: var(--tp-bar-bg);
		border: 1px solid var(--tp-bar-border);
		border-radius: var(--tp-bar-radius);
	}
	.mini-bar.vertical { flex-direction: column; padding: 6px 0; }
	.mini-bar.vertical .bar-group { flex-direction: column; }
	.bar-group { display: flex; gap: 3px; align-items: center; }
	.chip { width: 3px; height: 3px; border-radius: 50%; background: var(--tp-bar-dim); }
	.chip.current { width: 8px; border-radius: 3px; background: linear-gradient(90deg, var(--tp-accent), var(--tp-accent-to)); }
	.tick { width: 4px; height: 2px; border-radius: 1px; background: var(--tp-bar-label); }
	.status-dots .chip:last-child { background: var(--tp-accent); }
	.mini-panel {
		position: absolute;
		top: var(--tp-panel-top); left: 50%;
		width: var(--tp-panel-width);
		transform: translateX(-50%);
		display: flex; flex-direction: column;
		border: 1px solid var(--tp-panel-line);
		border-radius: var(--tp-panel-radius);
		background: var(--tp-panel-bg);
		box-shadow: 0 3px 8px #0004;
		padding: 4px var(--tp-row-inset);
	}
	.mini-search {
		display: flex; align-items: center; gap: 5px; padding: 0 5px;
		height: 14px; margin-bottom: 3px;
		border: 1px solid var(--tp-faint); border-radius: var(--tp-search-radius);
		background: var(--tp-glass);
	}
	.magnifier { position: relative; width: 5px; height: 5px; border: 1px solid var(--tp-ink); border-radius: 50%; }
	.magnifier::after { content: ""; position: absolute; right: -2px; bottom: -1px; width: 2px; height: 1px; transform: rotate(45deg); background: var(--tp-ink); }
	.query, .mini-text i { height: 2px; background: var(--tp-dim); border-radius: 1px; }
	.query { width: 34%; }
	.keycap { margin-left: auto; width: 8px; height: 5px; border: 1px solid var(--tp-dim); border-radius: 2px; }
	.search-rule { height: 1px; margin-bottom: 2px; background: var(--tp-faint); }
	.search-rule.gradient { background: linear-gradient(90deg, var(--tp-accent), transparent); }
	.mini-row { height: 14px; display: flex; align-items: center; gap: 5px; padding: 0 5px; border-radius: var(--tp-row-radius); }
	.mini-row.selected { background: var(--tp-selected-bg); }
	.mini-icon { width: 7px; height: 7px; border-radius: 2px; background: var(--tp-faint); }
	.selected .mini-icon { background: var(--tp-selected); }
	.row-key { width: 10px; height: 4px; margin-left: auto; border-radius: 2px; background: var(--tp-selected); }
	.stage .mini-search { border-color: var(--tp-dim); }
	.mini-text { display: flex; flex-direction: column; gap: 2px; }
	.mini-text i:last-child { width: 52%; height: 1px; background: var(--tp-faint); }
	.selected .mini-text i:first-child { background: var(--tp-ink); }
	.fallback { background: linear-gradient(140deg, var(--accent-soft), var(--bg)); }
	.fallback i { position: absolute; inset: 6px 8px auto; height: 8px; border-radius: 5px; background: var(--accent); }
	.fallback i + i { inset: 22px 16px 16px; height: auto; border: 1px solid var(--line); border-radius: 6px; background: var(--surface); }
	.cards {
		display: grid;
		grid-template-columns: repeat(auto-fill, minmax(200px, 1fr));
		gap: 8px;
		align-items: start;
	}

	.card {
		display: flex;
		flex-direction: column;
		align-items: stretch;
		gap: 10px;
		padding: 12px 14px;
		border-radius: 10px;
		text-align: left;
		background: var(--bg);
		border: 2px solid transparent;
		color: inherit;
		cursor: pointer;
	}

	.card:disabled {
		cursor: default;
		opacity: 0.7;
	}

	.card.on {
		border-color: var(--accent);
	}



	.meta {
		display: flex;
		flex-direction: column;
		min-width: 0;
	}

	.name {
		font-size: 14px;
	}

	.sub {
		font-size: 11px;
		color: var(--muted);
		text-transform: capitalize;
	}


	.foot {
		display: flex;
		align-items: center;
		gap: 12px;
		margin-top: 12px;
	}

	.status {
		color: var(--muted);
		font-size: 12px;
	}
</style>
