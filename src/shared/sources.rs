//! Publications the rigging rules rely on. Facts and numbers are restated in our own words and code;
//! no text is copied. Their publishers have not reviewed or endorsed this app.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SourceId {
    NolteSweep,
    NolteScull,
    RowingNz,
    Sykes,
    Waikato,
    WorldRowing,
    Concept2Rigging,
    Concept2Watts,
}

pub struct Source {
    pub author: &'static str,
    pub title: &'static str,
    pub url: &'static str,
    pub used_for: &'static str,
}

impl SourceId {
    pub const ALL: [SourceId; 8] = [
        SourceId::NolteSweep,
        SourceId::NolteScull,
        SourceId::RowingNz,
        SourceId::Sykes,
        SourceId::Waikato,
        SourceId::WorldRowing,
        SourceId::Concept2Rigging,
        SourceId::Concept2Watts,
    ];

    pub const fn source(self) -> Source {
        match self {
            SourceId::NolteSweep => Source {
                author: "Volker Nolte, Rowing News",
                title: "A primer on sweep rigging numbers",
                url: "https://www.rowingnews.com/a-primer-on-sweep-rigging-numbers/",
                used_for: "Sweep spread, inboard, oar length and height; changes for load, stroke length, fading and wind",
            },
            SourceId::NolteScull => Source {
                author: "Volker Nolte, Rowing News",
                title: "Rigging numbers for scullers",
                url: "https://www.rowingnews.com/rigging-numbers-for-scullers/",
                used_for: "Sculling span, inboard, oar length and height",
            },
            SourceId::RowingNz => Source {
                author: "Rowing New Zealand",
                title: "Rigging table",
                url: "https://rowingnz.kiwi/wp-content/uploads/2025/11/Rigging-table.pdf",
                used_for: "Length differences for doubles, quads and women scullers; wider spread for weaker technique",
            },
            SourceId::Sykes => Source {
                author: "Sykes Racing",
                title: "Standard rigging measurements",
                url: "https://cdn.shopify.com/s/files/1/1096/2066/files/Standard_Rigging_Measurements.pdf",
                used_for: "Shorter oars for junior, lightweight and women's crews",
            },
            SourceId::Waikato => Source {
                author: "Waikato Rowing Association and Laszlo Boats NZ",
                title: "The Kiwi Guide to Rigging",
                url: "https://www.rowingwaikato.co.nz/site_files/18704/upload_files/blog/TheKiwiGuidetoRigging.pdf?dl=1",
                used_for: "Lighter gearing for novices",
            },
            SourceId::WorldRowing => Source {
                author: "World Rowing (FISA) Coaching Development Programme",
                title: "Intermediate rigging",
                url: "https://worldrowing.com/wp-content/uploads/2020/12/Level3%EA%9E%89Chapter1%EA%9E%89IntermediateRigging_English.pdf",
                used_for: "Cross-check of club sweep numbers",
            },
            SourceId::Concept2Rigging => Source {
                author: "Concept2",
                title: "Oar rigging",
                url: "https://concept2.com.au/node/87",
                used_for: "Pitch range and usual settings",
            },
            SourceId::Concept2Watts => Source {
                author: "Concept2",
                title: "Pace-to-watts calculator",
                url: "https://concept2.com/training/watts-calculator",
                used_for: "Turning a 2k time into watts",
            },
        }
    }
}
