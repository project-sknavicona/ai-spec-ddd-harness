//! spec/stories/STORY-*.yaml：ストーリー（誰として・何をしたい・なぜなら）。

/// ストーリーの全体。3 つの項目を、人の言葉のまま書く。`who` は YAML の `as`。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Story {
    pub format: String,
    pub id: String,
    pub title: String,
    pub who: String,
    pub want: String,
    pub so_that: String,
    pub questions: Vec<StoryQuestion>,
}

spec_form!(Story "story" {
    format: Required, id: Required, title: Optional, who as "as": Required, want: Required, so_that: Required,
    questions: Optional,
});

/// 進める中で人に聞いた問いと、その答え。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct StoryQuestion {
    pub stage: String,
    pub q: String,
    pub a: String,
}

spec_form!(StoryQuestion "storyquestion" { stage: Optional, q: Required, a: Optional });
