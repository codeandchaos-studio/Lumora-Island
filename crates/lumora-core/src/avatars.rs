#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AvatarGroup {
    Boy,
    Girl,
}

#[derive(Debug, Clone, Copy)]
pub struct AvatarAsset {
    pub id: &'static str,
    pub group: AvatarGroup,
    pub label: &'static str,
    pub png_bytes: &'static [u8],
}

pub static AVATARS: &[AvatarAsset] = &[
    AvatarAsset { id: "boy_01", group: AvatarGroup::Boy, label: "Classic Wave", png_bytes: include_bytes!("../assets/avatars/boy_01.png") },
    AvatarAsset { id: "boy_02", group: AvatarGroup::Boy, label: "Chill Wink", png_bytes: include_bytes!("../assets/avatars/boy_02.png") },
    AvatarAsset { id: "boy_03", group: AvatarGroup::Boy, label: "Shades", png_bytes: include_bytes!("../assets/avatars/boy_03.png") },
    AvatarAsset { id: "boy_04", group: AvatarGroup::Boy, label: "Sharp Focus", png_bytes: include_bytes!("../assets/avatars/boy_04.png") },
    AvatarAsset { id: "boy_05", group: AvatarGroup::Boy, label: "Round Specs", png_bytes: include_bytes!("../assets/avatars/boy_05.png") },
    AvatarAsset { id: "boy_06", group: AvatarGroup::Boy, label: "Golden Wink", png_bytes: include_bytes!("../assets/avatars/boy_06.png") },
    AvatarAsset { id: "boy_07", group: AvatarGroup::Boy, label: "Sport Band", png_bytes: include_bytes!("../assets/avatars/boy_07.png") },
    AvatarAsset { id: "boy_08", group: AvatarGroup::Boy, label: "Confident", png_bytes: include_bytes!("../assets/avatars/boy_08.png") },
    AvatarAsset { id: "boy_09", group: AvatarGroup::Boy, label: "Big Laugh", png_bytes: include_bytes!("../assets/avatars/boy_09.png") },
    AvatarAsset { id: "boy_10", group: AvatarGroup::Boy, label: "Soft Smile", png_bytes: include_bytes!("../assets/avatars/boy_10.png") },
    AvatarAsset { id: "boy_11", group: AvatarGroup::Boy, label: "Center Part", png_bytes: include_bytes!("../assets/avatars/boy_11.png") },
    AvatarAsset { id: "boy_12", group: AvatarGroup::Boy, label: "Short Crop", png_bytes: include_bytes!("../assets/avatars/boy_12.png") },
    AvatarAsset { id: "boy_13", group: AvatarGroup::Boy, label: "Smart Specs", png_bytes: include_bytes!("../assets/avatars/boy_13.png") },
    AvatarAsset { id: "boy_14", group: AvatarGroup::Boy, label: "Headband", png_bytes: include_bytes!("../assets/avatars/boy_14.png") },
    AvatarAsset { id: "boy_15", group: AvatarGroup::Boy, label: "Bold Brow", png_bytes: include_bytes!("../assets/avatars/boy_15.png") },
    AvatarAsset { id: "boy_16", group: AvatarGroup::Boy, label: "Dark Shades", png_bytes: include_bytes!("../assets/avatars/boy_16.png") },
    AvatarAsset { id: "girl_01", group: AvatarGroup::Girl, label: "Classic Long", png_bytes: include_bytes!("../assets/avatars/girl_01.png") },
    AvatarAsset { id: "girl_02", group: AvatarGroup::Girl, label: "Top Bun Wink", png_bytes: include_bytes!("../assets/avatars/girl_02.png") },
    AvatarAsset { id: "girl_03", group: AvatarGroup::Girl, label: "Playful Wink", png_bytes: include_bytes!("../assets/avatars/girl_03.png") },
    AvatarAsset { id: "girl_04", group: AvatarGroup::Girl, label: "Star Bob", png_bytes: include_bytes!("../assets/avatars/girl_04.png") },
    AvatarAsset { id: "girl_05", group: AvatarGroup::Girl, label: "Warm Smile", png_bytes: include_bytes!("../assets/avatars/girl_05.png") },
    AvatarAsset { id: "girl_06", group: AvatarGroup::Girl, label: "High Bun", png_bytes: include_bytes!("../assets/avatars/girl_06.png") },
    AvatarAsset { id: "girl_07", group: AvatarGroup::Girl, label: "White Band", png_bytes: include_bytes!("../assets/avatars/girl_07.png") },
    AvatarAsset { id: "girl_08", group: AvatarGroup::Girl, label: "Curly Specs", png_bytes: include_bytes!("../assets/avatars/girl_08.png") },
    AvatarAsset { id: "girl_09", group: AvatarGroup::Girl, label: "Hair Clips", png_bytes: include_bytes!("../assets/avatars/girl_09.png") },
    AvatarAsset { id: "girl_10", group: AvatarGroup::Girl, label: "High Ponytail", png_bytes: include_bytes!("../assets/avatars/girl_10.png") },
];

pub fn find_avatar(id: &str) -> &'static AvatarAsset {
    AVATARS
        .iter()
        .find(|a| a.id.eq_ignore_ascii_case(id))
        .unwrap_or(&AVATARS[0])
}
