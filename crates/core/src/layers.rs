const BASE: [&str; 8] = ["NacreEdgeStrip", "AbraMenuBar", "AbraMissionWall", "AbraMissionStage", "AbraMission", "NacreDock", "AbraNotchShadow", "AbraNotch"];

const RAIL: &str = "AbraMenuBar";
const COVERED_BY_VISOR: [&str; 2] = ["AbraNotch", "AbraNotchShadow"];

pub fn order(front_to_back: &[(isize, &str)]) -> Vec<isize> {
    let floating = front_to_back.iter().filter(|w| !BASE.contains(&w.1));
    let based = BASE.iter().rev().flat_map(|layer| front_to_back.iter().filter(move |w| w.1 == *layer));
    floating.chain(based).map(|w| w.0).collect()
}

pub fn rail_in_front(front_to_back: &[(isize, &str)]) -> bool {
    let Some(rail) = front_to_back.iter().position(|w| w.1 == RAIL) else { return false };
    front_to_back.iter().skip(rail + 1).any(|w| COVERED_BY_VISOR.contains(&w.1) || !BASE.contains(&w.1))
}

#[cfg(test)]
mod tests {
    use super::*;

    const BAR: (isize, &str) = (1, "AbraMenuBar");
    const SHADOW: (isize, &str) = (2, "AbraNotchShadow");
    const VISOR: (isize, &str) = (3, "AbraNotch");
    const DOCK: (isize, &str) = (4, "NacreDock");
    const MENU: (isize, &str) = (5, "NacreMenu");
    const SEARCH: (isize, &str) = (6, "AbraSpotlight");

    fn at(stack: &[isize], w: (isize, &str)) -> usize {
        stack.iter().position(|h| *h == w.0).unwrap()
    }

    fn place(stack: &mut Vec<isize>, w: isize, after: Option<isize>) {
        stack.retain(|h| *h != w);
        let i = after.map_or(0, |a| stack.iter().position(|h| *h == a).unwrap() + 1);
        stack.insert(i, w);
    }

    #[test]
    fn popups_stay_over_the_visor_and_the_rail_goes_last() {
        let now = [BAR, MENU, DOCK, SEARCH, VISOR, SHADOW];
        assert_eq!(order(&now), vec![MENU.0, SEARCH.0, VISOR.0, SHADOW.0, DOCK.0, BAR.0]);
    }

    #[test]
    fn the_rail_never_covers_the_visor_while_windows_are_raised() {
        let now = [DOCK, MENU, VISOR, SHADOW, BAR];
        let mut stack: Vec<isize> = now.iter().map(|w| w.0).collect();
        let mut last = None;
        for w in order(&now) {
            place(&mut stack, w, last);
            last = Some(w);
            assert!(at(&stack, BAR) > at(&stack, VISOR) && at(&stack, BAR) > at(&stack, SHADOW), "{stack:?}");
        }
        assert_eq!(stack, order(&now));
    }

    #[test]
    fn several_strips_keep_their_order() {
        let now = [(7, "NacreEdgeStrip"), (8, "NacreEdgeStrip"), VISOR];
        assert_eq!(order(&now), vec![VISOR.0, 7, 8]);
    }

    #[test]
    fn rail_over_visor_or_shadow_is_noticed() {
        assert!(rail_in_front(&[BAR, VISOR, SHADOW]));
        assert!(rail_in_front(&[VISOR, BAR, SHADOW]));
        assert!(rail_in_front(&[BAR, MENU]));
        assert!(!rail_in_front(&[MENU, VISOR, SHADOW, DOCK, BAR]));
        assert!(!rail_in_front(&[VISOR, SHADOW]));
        assert!(!rail_in_front(&[]));
    }
}
