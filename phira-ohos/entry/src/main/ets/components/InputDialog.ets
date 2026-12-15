import {
  DIALOG_CORNER_RADIUS,
  ImmersiveButtonModifier,
  INPUT_CORNER_RADIUS,
} from "../utils/ImmersiveMaterialUtil";

@CustomDialog
export struct InputDialog {
  controller: CustomDialogController;
  onConfirm: (text: string) => void = () => {};
  onCancel: () => void = () => {};
  title: string = "输入";
  prompt?: string;
  defaultValue: string = "";
  mode: string = "text";
  okLabel: string = "确定";
  cancelLabel: string = "取消";
  @State private inputText: string = "";
  @State private cancelLit: boolean = false;
  @State private confirmLit: boolean = false;

  private readonly cancelIdleMod: ImmersiveButtonModifier = new ImmersiveButtonModifier(false, false);
  private readonly cancelActiveMod: ImmersiveButtonModifier = new ImmersiveButtonModifier(false, true);
  private readonly confirmIdleMod: ImmersiveButtonModifier = new ImmersiveButtonModifier(true, false);
  private readonly confirmActiveMod: ImmersiveButtonModifier = new ImmersiveButtonModifier(true, true);

  aboutToAppear(): void {
    this.inputText = this.defaultValue;
  }

  private submitConfirm(): void {
    this.onConfirm(this.inputText);
    this.controller.close();
  }

  private submitCancel(): void {
    this.onCancel();
    this.controller.close();
  }

  build() {
    Column() {
      Text(this.title)
        .fontSize(20)
        .fontWeight(FontWeight.Bold)
        .fontColor($r("sys.color.font_primary"))
        .maxLines(2)
        .textOverflow({ overflow: TextOverflow.Ellipsis })
        .textAlign(TextAlign.Center)
        .width("100%")
        .margin({ bottom: this.prompt ? 8 : 16 })

      if (this.prompt) {
        Text(this.prompt)
          .fontSize(14)
          .fontColor($r("sys.color.font_secondary"))
          .textAlign(TextAlign.Center)
          .width("100%")
          .margin({ bottom: 16 });
      }

      if (this.mode === "multiline") {
        TextArea({ text: this.inputText, placeholder: this.prompt })
          .backgroundColor($r("sys.color.comp_background_tertiary"))
          .placeholderColor($r("sys.color.font_tertiary"))
          .fontColor($r("sys.color.font_primary"))
          .caretColor($r("sys.color.brand"))
          .width("100%")
          .height(120)
          .padding({ left: 14, right: 14, top: 10, bottom: 10 })
          .borderRadius(INPUT_CORNER_RADIUS)
          .defaultFocus(true)
          .margin({ bottom: 20 })
          .onChange((value: string) => {
            this.inputText = value;
          });
      } else {
        TextInput({ text: this.inputText, placeholder: this.prompt })
          .type(this.mode === "password" ? InputType.Password : InputType.Normal)
          .showPasswordIcon(this.mode === "password")
          .enterKeyType(EnterKeyType.Done)
          .backgroundColor($r("sys.color.comp_background_tertiary"))
          .placeholderColor($r("sys.color.font_tertiary"))
          .fontColor($r("sys.color.font_primary"))
          .caretColor($r("sys.color.brand"))
          .width("100%")
          .height(48)
          .padding({ left: 16, right: 16 })
          .borderRadius(INPUT_CORNER_RADIUS)
          .defaultFocus(true)
          .margin({ bottom: 20 })
          .onChange((value: string) => {
            this.inputText = value;
          })
          .onSubmit(() => {
            this.submitConfirm();
          });
      }

      Row({ space: 12 }) {
        Button(this.cancelLabel)
          .layoutWeight(1)
          .attributeModifier(this.cancelLit ? this.cancelActiveMod : this.cancelIdleMod)
          .onTouch((event: TouchEvent) => {
            this.cancelLit = event.type === TouchType.Down || event.type === TouchType.Move;
          })
          .onHover((isHover: boolean) => {
            this.cancelLit = isHover;
          })
          .onClick(() => {
            this.submitCancel();
          });

        Button(this.okLabel)
          .layoutWeight(1)
          .attributeModifier(this.confirmLit ? this.confirmActiveMod : this.confirmIdleMod)
          .onTouch((event: TouchEvent) => {
            this.confirmLit = event.type === TouchType.Down || event.type === TouchType.Move;
          })
          .onHover((isHover: boolean) => {
            this.confirmLit = isHover;
          })
          .onClick(() => {
            this.submitConfirm();
          });
      }
      .width("100%")
    }
    .width("100%")
    .padding({ left: 24, right: 24, top: 24, bottom: 20 })
    .borderRadius(DIALOG_CORNER_RADIUS)
    .border({
      width: 0.5,
      color: $r("app.color.dialog_border_highlight"),
    });
  }
}
