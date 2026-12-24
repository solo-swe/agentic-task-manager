<script lang="ts" module>
  // Lucide's icons (https://lucide.dev, ISC license) from its package (T-432), as data: each icon is a list of SVG
  // elements with their attributes, imported by name so only these are bundled, and drawn here as elements, never as
  // markup. The dashboard makes no external requests. A new icon is one more import and entry here.
  //
  // `lucide` rather than its Svelte package: the same icons, but a component per icon made the page 14 kB larger
  // (5 kB gzipped); this way about 3 kB more than the embedded copies (2 kB gzipped).
  import {
    Apple,
    ArrowLeft,
    Bell,
    Bot,
    Calendar,
    Check,
    ChevronDown,
    ChevronLeft,
    ChevronRight,
    ChevronUp,
    ChevronsDownUp,
    ChevronsUpDown,
    CircleCheck,
    Code,
    Columns2,
    Copy,
    Ellipsis,
    EllipsisVertical,
    ExternalLink,
    Eye,
    FileDiff,
    FileText,
    Folder,
    GitBranch,
    GitCommitHorizontal,
    Globe,
    Grid2x2,
    GripVertical,
    Inbox,
    Info,
    Layers,
    LayoutDashboard,
    LayoutGrid,
    List,
    ListTodo,
    Maximize2,
    MessageSquare,
    Minus,
    Monitor,
    Moon,
    MoveHorizontal,
    Network,
    PanelLeft,
    PanelRight,
    Palette,
    Paperclip,
    Pause,
    Pencil,
    Pin,
    PinOff,
    Play,
    Plus,
    Printer,
    Radio,
    RefreshCw,
    Reply,
    RotateCcw,
    RotateCcwClock,
    Rows2,
    Scan,
    Search,
    Send,
    Server,
    Settings,
    SlidersHorizontal,
    Snowflake,
    SquareKanban,
    SquareTerminal,
    Sun,
    Tag,
    Trash2,
    TrendingUp,
    User,
    WrapText,
    X,
    type IconNode,
  } from 'lucide';

  /** The dashboard's icons by the names it uses (Lucide's, but `history`, which Lucide now calls rotate-ccw-clock) */
  export const ICONS = {
    apple: Apple,
    'arrow-left': ArrowLeft,
    bell: Bell,
    bot: Bot,
    calendar: Calendar,
    check: Check,
    'chevron-down': ChevronDown,
    'chevron-left': ChevronLeft,
    'chevron-right': ChevronRight,
    'chevron-up': ChevronUp,
    'chevrons-down-up': ChevronsDownUp,
    'chevrons-up-down': ChevronsUpDown,
    'circle-check': CircleCheck,
    code: Code,
    'columns-2': Columns2,
    copy: Copy,
    ellipsis: Ellipsis,
    'ellipsis-vertical': EllipsisVertical,
    'external-link': ExternalLink,
    eye: Eye,
    'file-diff': FileDiff,
    'file-text': FileText,
    folder: Folder,
    'git-branch': GitBranch,
    'git-commit': GitCommitHorizontal,
    globe: Globe,
    'grid-2x2': Grid2x2,
    'grip-vertical': GripVertical,
    history: RotateCcwClock,
    inbox: Inbox,
    info: Info,
    layers: Layers,
    'layout-dashboard': LayoutDashboard,
    'layout-grid': LayoutGrid,
    list: List,
    'list-todo': ListTodo,
    'maximize-2': Maximize2,
    'message-square': MessageSquare,
    minus: Minus,
    monitor: Monitor,
    moon: Moon,
    'move-horizontal': MoveHorizontal,
    network: Network,
    'panel-left': PanelLeft,
    'panel-right': PanelRight,
    palette: Palette,
    paperclip: Paperclip,
    pause: Pause,
    pencil: Pencil,
    pin: Pin,
    'pin-off': PinOff,
    play: Play,
    printer: Printer,
    plus: Plus,
    radio: Radio,
    'refresh-cw': RefreshCw,
    reply: Reply,
    'rotate-ccw': RotateCcw,
    'rows-2': Rows2,
    scan: Scan,
    search: Search,
    send: Send,
    server: Server,
    settings: Settings,
    'sliders-horizontal': SlidersHorizontal,
    snowflake: Snowflake,
    'square-kanban': SquareKanban,
    'square-terminal': SquareTerminal,
    sun: Sun,
    tag: Tag,
    'trash-2': Trash2,
    'trending-up': TrendingUp,
    user: User,
    'wrap-text': WrapText,
    x: X,
  } satisfies Record<string, IconNode>;

  export type IconName = keyof typeof ICONS;

  /** Icons drawn filled, as the embedded copies were */
  const FILLED: ReadonlySet<IconName> = new Set(['play']);
</script>

<script lang="ts">
  let { name, size = 16 }: { name: IconName; size?: number } = $props();
</script>

<svg
  class="icon icon-{name}"
  width={size}
  height={size}
  viewBox="0 0 24 24"
  fill={FILLED.has(name) ? 'currentColor' : 'none'}
  stroke="currentColor"
  stroke-width="2"
  stroke-linecap="round"
  stroke-linejoin="round"
  aria-hidden="true"
>
  {#each ICONS[name] as [tag, attrs], i (i)}
    <svelte:element this={tag} {...attrs} />
  {/each}
</svg>
