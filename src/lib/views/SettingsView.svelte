<script lang="ts">
  import StorageSettings from "$lib/components/StorageSettings.svelte";
  import NamingTemplateSettings from "$lib/components/NamingTemplateSettings.svelte";
  import QualitySettings from "$lib/components/QualitySettings.svelte";
  import FeedbackSettings from "$lib/components/FeedbackSettings.svelte";
  import UpdateSettings from "$lib/components/UpdateSettings.svelte";
  import { openCaptureFolder, openFileInViewer } from "$lib/api/system";
  import { appState } from "$lib/stores/appState.svelte";

  const config = $derived(appState.config!);
  const recentCapture = $derived(appState.recentCaptures[0] ?? null);
  const previewExtension = $derived(config.sdr_format === "Png" ? "png" : "jpg");
  const hdrExtension = $derived(config.hdr_mode === "SdrOnly" ? previewExtension : "jpg");
</script>

<div class="space-y-5 animate-fade-in">
  <StorageSettings
    saveDirectory={config.save_directory}
    folderOrganization={config.folder_organization}
    {recentCapture}
    onSelectDirectory={() => appState.handleSelectDirectory()}
    onOpenFolder={() => openCaptureFolder()}
    onOpenFile={(p) => openFileInViewer(p)}
    onChangeOrganization={(org) => appState.patchConfig({ folder_organization: org })}
  />

  <NamingTemplateSettings
    template={config.filename_template}
    {previewExtension}
    {hdrExtension}
    onChangeTemplate={(tmpl) => appState.patchConfig({ filename_template: tmpl }, 300)}
  />

  <QualitySettings
    sdrFormat={config.sdr_format}
    hdrMode={config.hdr_mode}
    hdrFormat={config.hdr_format}
    quality={config.quality}
    onChangeSdrFormat={(fmt) => appState.patchConfig({ sdr_format: fmt })}
    onChangeHdrMode={(mode) => appState.patchConfig({ hdr_mode: mode })}
    onChangeHdrFormat={(fmt) => appState.patchConfig({ hdr_format: fmt })}
    onChangeQuality={(q) => appState.patchConfig({ quality: q }, 250)}
  />

  <FeedbackSettings
    feedbackSound={config.feedback_sound}
    feedbackSoundVolume={config.feedback_sound_volume}
    feedbackOsd={config.feedback_osd}
    feedbackOsdDurationMs={config.feedback_osd_duration_ms}
    closeToTray={config.close_to_tray}
    autostart={config.autostart}
    silentAutostart={config.silent_autostart}
    autostartError={appState.autostartError}
    shortcut={config.shortcut}
    gameDvrEnabled={appState.gameDvrEnabled}
    gameDvrChangedNotice={appState.gameDvrChangedNotice}
    onToggleSound={(en) => appState.patchConfig({ feedback_sound: en })}
    onChangeVolume={(v) => appState.patchConfig({ feedback_sound_volume: v }, 250)}
    onToggleOsd={(en) => appState.patchConfig({ feedback_osd: en })}
    onChangeOsdDuration={(d) => appState.patchConfig({ feedback_osd_duration_ms: d })}
    onToggleCloseToTray={(en) => appState.patchConfig({ close_to_tray: en })}
    onToggleAutostart={(en) => appState.handleToggleAutostart(en)}
    onToggleSilentAutostart={(en) => appState.handleToggleSilentAutostart(en)}
    onToggleGameDvr={(en) => appState.handleToggleGameDvr(en)}
  />

  <UpdateSettings
    autoCheckUpdate={config.auto_check_update}
    updateChannel={config.update_channel}
    ignoredVersion={config.ignored_version}
    onToggleAutoCheck={(en) => appState.patchConfig({ auto_check_update: en })}
    onChangeChannel={(ch) => appState.patchConfig({ update_channel: ch })}
    onIgnoreVersion={(ver) => appState.patchConfig({ ignored_version: ver })}
  />
</div>
