// The app's ui layer: the single entry point for controls. Features import
// controls only from here, never from nsh/base, nsh-shadcn or
// nsh-icon-lucide, and never write colors, radii or font sizes. A look a
// feature needs becomes a variant here first. Every component is shown in
// the Gallery (src/ui/Gallery.tsx) in every variant, size and state.

// nsh-shadcn, as it is.
export {
  Alert,
  AlertDescription,
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
  AlertTitle,
  Badge,
  ButtonGroup,
  ButtonGroupSeparator,
  ButtonGroupText,
  Card,
  CardAction,
  CardContent,
  CardDescription,
  CardFooter,
  CardHeader,
  CardTitle,
  Checkbox,
  Collapsible,
  CollapsibleContent,
  CollapsibleTrigger,
  Combobox,
  Command,
  ContextMenu,
  ContextMenuCheckboxItem,
  ContextMenuItem,
  ContextMenuLabel,
  ContextMenuRadioItem,
  ContextMenuSeparator,
  ContextMenuShortcut,
  ContextMenuSub,
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
  DropdownMenu,
  DropdownMenuCheckboxItem,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuRadioItem,
  DropdownMenuSeparator,
  DropdownMenuShortcut,
  DropdownMenuSub,
  DropdownMenuTrigger,
  Empty,
  EmptyContent,
  EmptyDescription,
  EmptyHeader,
  EmptyMedia,
  EmptyTitle,
  Field,
  FieldContent,
  FieldDescription,
  FieldError,
  FieldGroup,
  FieldLabel,
  FieldLegend,
  FieldSeparator,
  FieldSet,
  FieldTitle,
  HoverCard,
  HoverCardContent,
  Item,
  ItemActions,
  ItemContent,
  ItemDescription,
  ItemGroup,
  ItemMedia,
  ItemSeparator,
  ItemTitle,
  Kbd,
  KbdGroup,
  Label,
  Popover,
  PopoverContent,
  PopoverDescription,
  PopoverHeader,
  PopoverTitle,
  Progress,
  RadioGroup,
  RadioGroupItem,
  ResizablePanel,
  ResizablePanelGroup,
  ScrollArea,
  ScrollBar,
  Separator,
  Sheet,
  SheetClose,
  SheetContent,
  SheetDescription,
  SheetFooter,
  SheetHeader,
  SheetTitle,
  Skeleton,
  Slider,
  Spinner,
  Switch,
  Tabs,
  TabsContent,
  TabsList,
  TabsTrigger,
  Textarea,
  Toaster,
  Toggle,
  ToggleGroup,
  ToggleGroupItem,
  Tooltip,
  TooltipContent,
  toast,
} from "nsh-shadcn";

// nsh-shadcn at the desktop density, with the app's icons.
export {
  Button,
  IconButton,
  IconToggle,
  type ButtonProps,
  type ButtonVariant,
  type IconButtonProps,
  type IconToggleProps,
  type IconToggleTone,
} from "./Button";
export { ColorPicker, parseHex, tracePalette, type ColorPickerProps } from "./ColorPicker";
export { Input, type InputProps } from "./Input";
export { WaveScrollBar, type WaveScrollBarProps } from "./WaveScrollBar";
export { Select, type SelectItem, type SelectProps } from "./Select";

// The gap components, on nsh/base.
export { ActivityBar, type ActivityBarProps, type ActivityItem } from "./ActivityBar";
export { AppMenuBar, type AppMenuBarProps } from "./AppMenuBar";
export { Split, SplitPanel, type SplitPanelProps, type SplitProps } from "./Split";
export * from "./DataTable";
export { DocumentTabs, type DocumentTab, type DocumentTabsProps } from "./DocumentTabs";
export * from "./Dock";
export { TitleBar, type TitleBarProps } from "./TitleBar";
export { NumberInput, type NumberInputProps } from "./NumberInput";
export {
  Toolbar,
  ToolbarText,
  type ToolbarAction,
  type ToolbarGroupSpec,
  type ToolbarProps,
} from "./Toolbar";
export { Icon, iconPoints, type IconProps, type IconSize } from "./Icon";
export { icons, type IconName } from "./icons";
export { hint } from "./Tooltip";

// Foundations.
export * from "./density";
export * from "./motion";
export * from "./tokens";
