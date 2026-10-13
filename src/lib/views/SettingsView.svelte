<script lang="ts">
  import type {
    AppConfig,
    CaptureFinishedPayload,
    FolderOrganization,
    HdrFormat,
    HdrMode,
    SdrFormat,
  } from "$lib/api/types";
  import StorageSettings from "$lib/components/StorageSettings.svelte";
  import NamingTemplateSettings from "$lib/components/NamingTemplateSettings.svelte";
  import QualitySettings from "$lib/components/QualitySettings.svelte";
  import FeedbackSettings from "$lib/components/FeedbackSettings.svelte";
  import { openCaptureFolder, openFileInViewer } from "$lib/api/system";

  let {
    config,
    recentCapture,
    gameDvrEnabled,
    onSelectDirectory,
    onChangeFolderOrganization,
    onChangeNamingTemplate,
    onChangeSdrFormat,
    onChangeHdrMode,
    onChangeHdrFormat,
    onChangeQuality,
    onToggleSound,
    onChangeSoundVolume,
    onToggleOsd,
    onChangeOsdDuration,
    onToggleCloseToTray,
    onToggleAutostart,
    onToggleSilentAutostart,
    onToggleGameDvr
  }: {
    config: AppConfig;
    recentCapture: CaptureFinishedPayload | null;
    gameDvrEnabled: boolean;
    onSelectDirectory: () => void;
    onChangeFolderOrganization: (org: FolderOrganization) => void;
    onChangeNamingTemplate: (tmpl: string) => void;
    onChangeSdrFormat: (fmt: SdrFormat) => void;
    onChangeHdrMode: (mode: HdrMode) => void;
    onChangeHdrFormat: (fmt: HdrFormat) => void;
    onChangeQuality: (q: number) => void;
    onToggleSound: (en: boolean) => void;
    onChangeSoundVolume: (v: number) => void;
    onToggleOsd: (en: boolean) => void;
    onChangeOsdDuration: (d: number) => void;
    onToggleCloseToTray: (en: boolean) => void;
    onToggleAutostart: (en: boolean) => void;
    onToggleSilentAutostart: (en: boolean) => void;
    onToggleGameDvr: (en: boolean) => void;
  } = $props();
</script>

<div class="space-y-5 animate-fade-in">
  <!-- 1. 存储位置与归档 (Storage & Folders) -->
  <StorageSettings
    saveDirectory={config.save_directory}
    folderOrganization={config.folder_organization}
    recentCapture={recentCapture}
    onSelectDirectory={onSelectDirectory}
    onOpenFolder={() => openCaptureFolder()}
    onOpenFile={(p) => openFileInViewer(p)}
    onChangeOrganization={onChangeFolderOrganization}
  />

  <!-- 2. 文件名模版自定义 (Filename Templating) -->
  <NamingTemplateSettings
    template={config.filename_template}
    onChangeTemplate={onChangeNamingTemplate}
  />

  <!-- 3. 图片格式与画质偏好 (Quality & SDR/HDR Policy) -->
  <QualitySettings
    sdrFormat={config.sdr_format}
    hdrMode={config.hdr_mode}
    hdrFormat={config.hdr_format}
    quality={config.quality}
    onChangeSdrFormat={onChangeSdrFormat}
    onChangeHdrMode={onChangeHdrMode}
    onChangeHdrFormat={onChangeHdrFormat}
    onChangeQuality={onChangeQuality}
  />

  <!-- 4. 快门反馈与系统托盘管理 (Feedback & System) -->
  <FeedbackSettings
    feedbackSound={config.feedback_sound}
    feedbackSoundVolume={config.feedback_sound_volume}
    feedbackOsd={config.feedback_osd}
    feedbackOsdDurationMs={config.feedback_osd_duration_ms}
    closeToTray={config.close_to_tray}
    autostart={config.autostart}
    silentAutostart={config.silent_autostart}
    onToggleSound={onToggleSound}
    onChangeVolume={onChangeSoundVolume}
    onToggleOsd={onToggleOsd}
    onChangeOsdDuration={onChangeOsdDuration}
    onToggleCloseToTray={onToggleCloseToTray}
    onToggleAutostart={onToggleAutostart}
    onToggleSilentAutostart={onToggleSilentAutostart}
    gameDvrEnabled={gameDvrEnabled}
    onToggleGameDvr={onToggleGameDvr}
  />
</div>
