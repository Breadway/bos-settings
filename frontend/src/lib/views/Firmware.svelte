<script lang="ts">
	import { onMount } from "svelte";
	import { invoke } from "@tauri-apps/api/core";
	import { runStreamed } from "$lib/streaming";
	import ViewScaffold from "$lib/components/ViewScaffold.svelte";
	import Group from "$lib/components/Group.svelte";
	import LogView from "$lib/components/LogView.svelte";
	import {
		OFF_GUIDANCE_STEPS,
		canEnableSecureBoot,
		fallbackSecureBootStatus,
		secureBootEnableFailure,
		secureBootMessage,
		secureBootNote,
		type SecureBootFailure,
		type SecureBootStatus,
	} from "$lib/secureBoot";

	interface FwDevice {
		name: string;
		version: string;
		security_database: boolean;
	}

	let devices = $state<FwDevice[] | null>(null);
	let secureBoot = $state<SecureBootStatus | null>(null);
	let log = $state<string[]>([]);
	let busy = $state(false);
	let secureBusy = $state(false);
	let secureFailure = $state<SecureBootFailure | null>(null);
	let canEnable = $derived(secureBoot ? canEnableSecureBoot(secureBoot.state) : false);

	async function refresh() {
		devices = await invoke<FwDevice[]>("get_updatable_firmware");
	}

	async function refreshSecureBoot() {
		try {
			secureBoot = await invoke<SecureBootStatus>("get_secure_boot_status");
		} catch (e) {
			secureBoot = fallbackSecureBootStatus(`${e}`);
		}
	}

	onMount(() => {
		refresh();
		refreshSecureBoot();
	});

	function appendLine(line: string) {
		log = [...log, line];
	}

	async function checkForUpdates() {
		log = [];
		busy = true;
		await runStreamed("fwupd_refresh", {}, appendLine);
		busy = false;
		await refresh();
	}

	async function updateAll() {
		log = [];
		busy = true;
		await runStreamed("fwupd_update", {}, appendLine);
		busy = false;
		await refresh();
	}

	async function enableSecureBoot() {
		if (!secureBoot || !canEnableSecureBoot(secureBoot.state)) return;
		log = [];
		secureFailure = null;
		secureBusy = true;
		const output: string[] = [];
		try {
			const ok = await runStreamed("enable_secure_boot", {}, (line) => {
				output.push(line);
				appendLine(line);
			});
			if (!ok) secureFailure = secureBootEnableFailure(output.join("\n"));
		} catch (e) {
			const detail = `${e}`;
			output.push(detail);
			log = [...log, detail];
			secureFailure = secureBootEnableFailure(detail);
		} finally {
			secureBusy = false;
			await refreshSecureBoot();
		}
	}
</script>

<ViewScaffold title="Firmware">
	<Group title="Device firmware" hint="Updates for the computer itself: the BIOS, camera, dock and other parts that support it.">
		{#if devices === null}
			<p class="muted">Loading…</p>
		{:else if devices.filter((d) => !d.security_database).length === 0}
			<p class="muted">No parts of this computer can update their firmware from here.</p>
		{:else}
			{#each devices.filter((d) => !d.security_database) as dev, i (`${dev.name}:${i}`)}
				<div class="ui-item"><div class="lb"><b>{dev.name}</b><small>Version {dev.version}</small></div></div>
			{/each}
		{/if}
		{#if devices?.some((d) => d.security_database)}
			<details class="ui-disclosure">
				<summary>Secure Boot certificate lists ({devices.filter((d) => d.security_database).length})</summary>
				<p class="muted">Lists of trusted and revoked boot software. They update together with the firmware.</p>
				{#each devices.filter((d) => d.security_database) as dev, i (`${dev.name}:${i}`)}
					<div class="ui-item"><div class="lb"><b>{dev.name}</b><small>Version {dev.version}</small></div></div>
				{/each}
			</details>
		{/if}
		<div class="foot">
			<button class="btn small" disabled={busy || secureBusy} onclick={checkForUpdates}>{busy ? "Working…" : "Check for firmware updates"}</button>
			{#if devices?.length}<button class="btn small primary" disabled={busy || secureBusy} onclick={updateAll}>Install firmware updates</button>{/if}
		</div>
		{#if log.length}<details class="ui-disclosure"><summary>Details</summary><LogView lines={log} /></details>{/if}
	</Group>
	<Group title="Secure Boot">
		{#if secureBoot === null}
			<p class="muted">Checking Secure Boot…</p>
		{:else}
			<p class="muted">{secureBootMessage(secureBoot)}</p>
			{#if secureBoot.state === "off"}
				<ol class="steps">
					{#each OFF_GUIDANCE_STEPS as step}<li>{step}</li>{/each}
				</ol>
			{/if}
			{#if secureBootNote(secureBoot)}<p class="muted">{secureBootNote(secureBoot)}</p>{/if}
			{#if secureBoot.state === "unknown" && secureBoot.error}<p class="muted">Could not check Secure Boot: {secureBoot.error}</p>{/if}
			{#if secureFailure}<p class="muted bad" role="alert">{secureFailure.message}</p>{/if}
			<div class="foot">
				<button class="btn small primary" disabled={!canEnable || busy || secureBusy} onclick={enableSecureBoot}>Enable Secure Boot</button>
			</div>
		{/if}
	</Group>
</ViewScaffold>

<style>
	.muted { color:var(--muted); font-size:12.5px; margin:4px 2px 8px; }
	.bad { color:var(--red); }
	.steps { color:var(--muted); font-size:12.5px; margin:4px 2px 8px; padding-left:20px; }
	.steps li { margin-bottom:4px; }
	.foot { display:flex; gap:8px; flex-wrap:wrap; padding:6px 0 10px; }
</style>
