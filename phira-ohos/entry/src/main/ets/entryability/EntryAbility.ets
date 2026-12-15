import { AbilityConstant, ConfigurationConstant, UIAbility, Want } from "@kit.AbilityKit";
import { hiAppEvent } from "@kit.PerformanceAnalysisKit";
import { window } from "@kit.ArkUI";
import { BusinessError, deviceInfo } from "@kit.BasicServicesKit";
import { copyUriToTempFile, executeClearCacheTask } from "../utils/AbilityUtils";
import { Logger } from "../utils/Logger";
import { XComponentHolder } from "../utils/XComponentHolder";

const CRASH_WATCHER_NAME: string = "gameCrashWatcher";

export default class EntryAbility extends UIAbility {
  private mainWindow: window.Window | null = null;
  private crashWatcherRegistered: boolean = false;

  onCreate(want: Want, _launchParam: AbilityConstant.LaunchParam): void {
    try {
      this.context
        .getApplicationContext()
        .setColorMode(ConfigurationConstant.ColorMode.COLOR_MODE_NOT_SET);
    } catch (err) {
      Logger.error(`Failed to set colorMode: ${JSON.stringify(err)}`);
    }
    Logger.info("Ability onCreate");
    this.registerCrashWatcher();
    this.handleWant(want);
  }

  private registerCrashWatcher(): void {
    const watcher: hiAppEvent.Watcher = {
      name: CRASH_WATCHER_NAME,
      appEventFilters: [{ domain: hiAppEvent.domain.OS, names: [hiAppEvent.event.APP_CRASH] }],
      onReceive: (_domain: string, appEventGroups: Array<hiAppEvent.AppEventGroup>) => {
        for (const group of appEventGroups) {
          for (const info of group.appEventInfos) {
            const externalLog = info.params["external_log"] as string[];
            if (externalLog && externalLog.length > 0) {
              AppStorage.setOrCreate("pendingCrashLog", externalLog[0]);
            }
          }
        }
      },
    };
    try {
      hiAppEvent.addWatcher(watcher);
      this.crashWatcherRegistered = true;
    } catch (err) {
      Logger.error(`Failed to add crash watcher: ${JSON.stringify(err)}`);
    }
  }

  onNewWant(want: Want, _launchParam: AbilityConstant.LaunchParam): void {
    Logger.info("Ability onNewWant");
    this.handleWant(want);
  }

  private async handleWant(want: Want): Promise<void> {
    if (!want.uri) {
      executeClearCacheTask(this.context.cacheDir);
      return;
    }
    Logger.info(`Received file URI: ${want.uri}`);
    try {
      const tempFilePath = await copyUriToTempFile(this.context, want.uri);
      if (!tempFilePath) {
        Logger.error("Failed to copy file to temp directory");
        return;
      }
      AppStorage.setOrCreate("pendingImportFile", tempFilePath);
      Logger.info(`Saved pending import file: ${tempFilePath}`);
    } catch (err) {
      Logger.error(`Failed to handle file import: ${JSON.stringify(err)}`);
    }
  }

  onDestroy(): void {
    if (this.crashWatcherRegistered) {
      try {
        hiAppEvent.removeWatcher({ name: CRASH_WATCHER_NAME });
        this.crashWatcherRegistered = false;
      } catch (err) {
        Logger.warn(`Failed to remove crash watcher: ${JSON.stringify(err)}`);
      }
    }
    Logger.info("Ability onDestroy");
  }

  private async configureImmersiveWindow(windowClass: window.Window): Promise<void> {
    try {
      windowClass.setWindowBackgroundColor("#000000");
    } catch (e) {
      Logger.warn(`Failed to setWindowBackgroundColor: ${JSON.stringify(e)}`);
    }
    try {
      windowClass.setWindowDecorVisible(false);
    } catch (e) {
      Logger.warn(`Failed to setWindowDecorVisible: ${JSON.stringify(e)}`);
    }
    try {
      await windowClass.setWindowKeepScreenOn(true);
    } catch (e) {
      Logger.warn(`Failed to setWindowKeepScreenOn: ${JSON.stringify(e)}`);
    }
    if (deviceInfo.deviceType !== "2in1") {
      try {
        await windowClass.setPreferredOrientation(window.Orientation.AUTO_ROTATION_LANDSCAPE);
      } catch (e) {
        Logger.warn(`Failed to setPreferredOrientation: ${JSON.stringify(e)}`);
      }
    }
    try {
      await windowClass.setWindowLayoutFullScreen(true);
      await windowClass.setWindowSystemBarEnable([]);
      await windowClass.setWindowSystemBarProperties({
        statusBarColor: "#00000000",
        navigationBarColor: "#00000000",
        statusBarContentColor: "#FFFFFF",
        navigationBarContentColor: "#FFFFFF",
      });
    } catch (e) {
      Logger.warn(`Failed to configure full-screen system bars: ${JSON.stringify(e)}`);
    }
    try {
      await windowClass.setSpecificSystemBarEnabled("navigationIndicator", false);
    } catch (e) {
      Logger.warn(`Failed to hide navigationIndicator: ${JSON.stringify(e)}`);
    }
  }

  onWindowStageCreate(windowStage: window.WindowStage): void {
    Logger.info("Ability onWindowStageCreate");
    windowStage.getMainWindow(async (err: BusinessError, windowClass: window.Window) => {
      if (err.code) {
        Logger.error(
          `Failed to obtain the main window. Code: ${err.code}, message: ${err.message}`,
        );
        return;
      }
      this.mainWindow = windowClass;
      await this.configureImmersiveWindow(windowClass);
    });
    windowStage.loadContent("pages/Index", (err) => {
      if (err.code) {
        Logger.error(`Failed to load content: ${JSON.stringify(err)}`);
        return;
      }
      if (this.mainWindow !== null) {
        try {
          this.mainWindow.setWindowBackgroundColor("#000000");
        } catch (e) {
          Logger.warn(`Post-load setWindowBackgroundColor failed: ${JSON.stringify(e)}`);
        }
      }
    });
  }

  onWindowStageDestroy(): void {
    this.mainWindow = null;
    Logger.info("Ability onWindowStageDestroy");
  }

  onForeground(): void {
    Logger.info("Ability onForeground");
    if (this.mainWindow !== null) {
      this.mainWindow
        .setSpecificSystemBarEnabled("navigationIndicator", false)
        .catch((e: BusinessError) => {
          Logger.warn(`onForeground hide navigationIndicator failed: ${e.code} ${e.message}`);
        });
    }
    XComponentHolder.ifPresent((ctx: ESObject): void => {
      ctx.onForeground();
    });
  }

  onBackground(): void {
    Logger.info("Ability onBackground");
    XComponentHolder.ifPresent((ctx: ESObject): void => {
      ctx.onBackground();
    });
  }
}
