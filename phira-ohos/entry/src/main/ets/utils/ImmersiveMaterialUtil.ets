import { hdsEffect } from "@kit.UIDesignKit";
import { uiEffect } from "@kit.ArkGraphics2D";
import { deviceInfo } from "@kit.BasicServicesKit";
import { Logger } from "./Logger";

const HDS_CORE_SYSCAP: string = "SystemCapability.UIDesign.HDSComponent.Core";

export const DIALOG_CORNER_RADIUS: number = 32;
export const INPUT_CORNER_RADIUS: number = 16;

export const DIALOG_BLUR_OPTIONS: BackgroundBlurStyleOptions = {
  colorMode: ThemeColorMode.SYSTEM,
  adaptiveColor: AdaptiveColor.AVERAGE,
  policy: BlurStyleActivePolicy.FOLLOWS_WINDOW_ACTIVE_STATE,
  scale: 1.0,
};

export function isHdsEffectSupported(): boolean {
  try {
    return canIUse(HDS_CORE_SYSCAP);
  } catch (err) {
    Logger.warn(`canIUse check failed: ${JSON.stringify(err)}`);
    return false;
  }
}

export function isHarmonyOs7ImmersiveAvailable(): boolean {
  try {
    return deviceInfo.sdkApiVersion >= 26;
  } catch {
    return false;
  }
}

export function buildPointLightEffect(
  illuminatedType: hdsEffect.PointLightIlluminatedType,
  sourceType: hdsEffect.PointLightSourceType = hdsEffect.PointLightSourceType.NONE,
): uiEffect.VisualEffect | undefined {
  if (!isHdsEffectSupported()) {
    return undefined;
  }
  try {
    return new hdsEffect.HdsEffectBuilder()
      .pointLight({
        illuminatedType,
        sourceType,
      })
      .buildEffect();
  } catch (err) {
    Logger.warn(`Failed to build HDS pointLight effect: ${JSON.stringify(err)}`);
    return undefined;
  }
}

export class ImmersiveButtonModifier implements AttributeModifier<ButtonAttribute> {
  private readonly emphasized: boolean;
  private readonly active: boolean;

  constructor(emphasized: boolean, active: boolean = false) {
    this.emphasized = emphasized;
    this.active = active;
  }

  applyNormalAttribute(instance: ButtonAttribute): void {
    instance.type(ButtonType.Capsule);
    instance.height(40);
    instance.hoverEffect(HoverEffect.Highlight);
    if (this.emphasized) {
      instance.backgroundColor($r("sys.color.comp_background_emphasize"));
      instance.fontColor($r("sys.color.font_on_primary"));
      instance.fontWeight(FontWeight.Medium);
    } else {
      instance.backgroundColor($r("sys.color.comp_background_tertiary"));
      instance.fontColor($r("sys.color.font_primary"));
      instance.fontWeight(FontWeight.Medium);
    }

    const effect = buildPointLightEffect(
      hdsEffect.PointLightIlluminatedType.BORDER_CONTENT,
      this.active ? hdsEffect.PointLightSourceType.BRIGHT : hdsEffect.PointLightSourceType.NONE,
    );
    if (effect !== undefined) {
      instance.visualEffect(effect);
    }
  }
}
