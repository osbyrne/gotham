import { Schema } from "effect";

export const ThemeMode = Schema.Literals(["light", "dark"]);
export type ThemeMode = typeof ThemeMode.Type;

export interface StoryChapter {
  readonly id: string;
  readonly numeral: string;
  readonly heading: string;
  readonly paragraphs: ReadonlyArray<string>;
  readonly pullQuote?: string;
}

export interface StoryContent {
  readonly title: string;
  readonly lead: string;
  readonly chapters: ReadonlyArray<StoryChapter>;
  readonly ending: {
    readonly heading: string;
    readonly copy: string;
    readonly downloadLabel: string;
    readonly downloadNotice: string;
  };
}

export const STORY: StoryContent = {
  title: "Lorem ipsum dolor sit amet",
  lead: "Consectetur adipiscing elit, sed do eiusmod tempor incididunt ut labore et dolore magna aliqua.",
  chapters: [
    {
      id: "chapter-1",
      numeral: "I",
      heading: "Ut enim ad minim veniam",
      paragraphs: [
        "Lorem ipsum dolor sit amet, consectetur adipiscing elit. Sed do eiusmod tempor incididunt ut labore et dolore magna aliqua. Ut enim ad minim veniam, quis nostrud exercitation ullamco laboris nisi ut aliquip ex ea commodo consequat.",
        "Duis aute irure dolor in reprehenderit in voluptate velit esse cillum dolore eu fugiat nulla pariatur. Excepteur sint occaecat cupidatat non proident, sunt in culpa qui officia deserunt mollit anim id est laborum.",
      ],
    },
    {
      id: "chapter-2",
      numeral: "II",
      heading: "Sed ut perspiciatis unde omnis",
      paragraphs: [
        "Sed ut perspiciatis unde omnis iste natus error sit voluptatem accusantium doloremque laudantium, totam rem aperiam, eaque ipsa quae ab illo inventore veritatis et quasi architecto beatae vitae dicta sunt explicabo.",
        "Nemo enim ipsam voluptatem quia voluptas sit aspernatur aut odit aut fugit, sed quia consequuntur magni dolores eos qui ratione voluptatem sequi nesciunt. Neque porro quisquam est, qui dolorem ipsum quia dolor sit amet.",
      ],
      pullQuote:
        "Ut enim ad minima veniam, quis nostrum exercitationem ullam corporis suscipit laboriosam, nisi ut aliquid ex ea commodi consequatur.",
    },
    {
      id: "chapter-3",
      numeral: "III",
      heading: "At vero eos et accusamus",
      paragraphs: [
        "At vero eos et accusamus et iusto odio dignissimos ducimus qui blanditiis praesentium voluptatum deleniti atque corrupti quos dolores et quas molestias excepturi sint occaecati cupiditate non provident.",
        "Similique sunt in culpa qui officia deserunt mollitia animi, id est laborum et dolorum fuga. Et harum quidem rerum facilis est et expedita distinctio. Nam libero tempore, cum soluta nobis est eligendi optio cumque nihil impedit.",
        "Temporibus autem quibusdam et aut officiis debitis aut rerum necessitatibus saepe eveniet ut et voluptates repudiandae sint et molestiae non recusandae.",
      ],
    },
    {
      id: "chapter-4",
      numeral: "IV",
      heading: "Quis autem vel eum iure",
      paragraphs: [
        "Itaque earum rerum hic tenetur a sapiente delectus, ut aut reiciendis voluptatibus maiores alias consequatur aut perferendis doloribus asperiores repellat. Quis autem vel eum iure reprehenderit qui in ea voluptate velit esse quam nihil molestiae consequatur.",
        "Vel illum qui dolorem eum fugiat quo voluptas nulla pariatur. Nam libero tempore, cum soluta nobis est eligendi optio cumque nihil impedit quo minus id quod maxime placeat facere possimus, omnis voluptas assumenda est.",
      ],
    },
  ],
  ending: {
    heading: "Omnis dolor repellendus",
    copy: "Et harum quidem rerum facilis est et expedita distinctio. Temporibus autem quibusdam et aut officiis debitis aut rerum necessitatibus saepe eveniet.",
    downloadLabel: "Download",
    downloadNotice: "Lorem ipsum dolor sit amet (download not available yet).",
  },
};
