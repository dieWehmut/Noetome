use super::science_risk_in;

#[test]
fn historical_reviews_block_any_tuzhong() {
    for value in [
        "在多幅地图中比较区域。",
        "在两幅地图中比较区域。",
        "图中显示区域边界。",
    ] {
        assert_eq!(science_risk_in(value, false), Some("依赖视觉"), "{value}");
    }
}

#[test]
fn verbatim_reviews_allow_only_generic_maps() {
    for value in [
        "在多幅地图中比较区域。",
        "在两幅地图中比较区域。",
        "在每幅地图中核对边界。",
    ] {
        assert_eq!(science_risk_in(value, true), None, "{value}");
    }
}

#[test]
fn verbatim_reviews_block_specific_visual_references() {
    for value in [
        "在这幅地图中比较区域。",
        "在这两幅地图中比较区域。",
        "图中显示区域边界。",
        "图示说明区域边界。",
        "配图展示区域边界。",
        "箭头指向区域边界。",
        "左图展示区域边界。",
        "如图展示区域边界。",
    ] {
        assert_eq!(science_risk_in(value, true), Some("依赖视觉"), "{value}");
    }
}

#[test]
fn verbatim_reviews_block_a_second_visual_reference() {
    for value in [
        "在多幅地图中比较区域，再在这幅地图中核对边界。",
        "在多幅地图中比较区域，箭头指向边界。",
    ] {
        assert_eq!(science_risk_in(value, true), Some("依赖视觉"), "{value}");
    }
}

#[test]
fn verbatim_reviews_still_isolate_numeric_formula_and_charge() {
    assert_eq!(
        science_risk_in("在两幅地图中比较100处区域。", true),
        Some("数值或单位")
    );
    assert_eq!(
        science_risk_in("在两幅地图中比较公式。", true),
        Some("公式、单位或电荷")
    );
    assert_eq!(
        science_risk_in("在两幅地图中观察电荷分布。", true),
        Some("公式、单位或电荷")
    );
}
