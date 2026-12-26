use super::banner;
use nacre_core::notch::alerts::Toast;
use windows::core::{Interface, Result, BSTR};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, IUIAutomationElement, IUIAutomationInvokePattern, TreeScope_Descendants, UIA_AutomationIdPropertyId, UIA_ButtonControlTypeId, UIA_ControlTypePropertyId,
    UIA_EditControlTypeId, UIA_InvokePatternId,
};

const PLAIN: &str = "NormalToastView";
const OWN_BUTTONS: [&str; 2] = ["SettingsButton", "DismissButton"];

struct Tree {
    uia: IUIAutomation,
    root: IUIAutomationElement,
}

impl Tree {
    fn open() -> Option<Tree> {
        let hwnd = banner::showing()?;
        unsafe {
            let uia: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?;
            let root = uia.ElementFromHandle(hwnd).ok()?;
            Some(Tree { uia, root })
        }
    }

    fn by_id(&self, id: &str) -> Option<IUIAutomationElement> {
        unsafe {
            let want = self.uia.CreatePropertyCondition(UIA_AutomationIdPropertyId, &VARIANT::from(BSTR::from(id))).ok()?;
            self.root.FindFirst(TreeScope_Descendants, &want).ok()
        }
    }

    fn of_type(&self, kind: i32) -> Vec<IUIAutomationElement> {
        let find = || -> Result<Vec<IUIAutomationElement>> {
            unsafe {
                let want = self.uia.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(kind))?;
                let all = self.root.FindAll(TreeScope_Descendants, &want)?;
                (0..all.Length()?).map(|i| all.GetElement(i)).collect()
            }
        };
        find().unwrap_or_default()
    }

    fn action(&self) -> Option<IUIAutomationElement> {
        self.of_type(UIA_ButtonControlTypeId.0).into_iter().find(|b| unsafe { b.CurrentAutomationId() }.is_ok_and(|id| !OWN_BUTTONS.contains(&id.to_string().as_str())))
    }
}

fn invoke(e: &IUIAutomationElement) -> bool {
    let press = || -> Result<()> { unsafe { e.GetCurrentPattern(UIA_InvokePatternId)?.cast::<IUIAutomationInvokePattern>()?.Invoke() } };
    press().is_ok()
}

fn words(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn look() -> Option<Toast> {
    let tree = Tree::open()?;
    if tree.by_id(PLAIN).is_none() {
        return (!tree.of_type(UIA_ButtonControlTypeId.0).is_empty()).then_some(Toast::Special);
    }
    Some(if !tree.of_type(UIA_EditControlTypeId.0).is_empty() {
        Toast::Reply
    } else if tree.action().is_some() {
        Toast::Buttons
    } else {
        Toast::Plain
    })
}

pub fn press(title: &str) -> bool {
    let Some(tree) = Tree::open() else { return false };
    let shown = tree.by_id("Title").and_then(|t| unsafe { t.CurrentName() }.ok()).map(|t| words(&t.to_string()));
    shown.is_some_and(|t| t == words(title)) && tree.by_id(PLAIN).is_some_and(|t| invoke(&t))
}

pub fn dismiss() -> bool {
    Tree::open().and_then(|t| t.by_id("DismissButton")).is_some_and(|b| invoke(&b))
}

pub fn focus() -> bool {
    let Some(tree) = Tree::open() else { return false };
    let first = tree.of_type(UIA_EditControlTypeId.0).into_iter().next().or_else(|| tree.action());
    first.is_some_and(|e| unsafe { e.SetFocus() }.is_ok())
}
