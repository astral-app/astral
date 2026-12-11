// astral's UI primitives: ui-sdk behaviour, astral styling (styles/tokens.css and styles/parts.css).

// Parts without a wrapper here (Menu, Dialog, Popover…) are used straight from @ui-sdk/solid;
// parts.css styles them by data-slot, and button-shaped parts take `data-variant`.
export { Button, Spinner, type ButtonProps, type ButtonVariant } from './button';
export { TextField, type TextFieldProps } from './text-field';
export { Segmented, type SegmentedProps } from './segmented';
export { Tabs, TabsList, TabsPanel, TabsTab } from './tabs';
export { Tooltip, type TooltipProps } from './tooltip';
export { Switch, type SwitchProps } from './switch';
export { Chips, type ChipsProps } from './chips';
export { Toaster, toast } from './toast';
