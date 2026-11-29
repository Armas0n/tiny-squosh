import { Select } from '@kobalte/core/select';
import { Show } from 'solid-js';
import { Icon } from './Icon';

interface SelectOption<Value extends string> {
  value: Value;
  label: string;
  description?: string;
}

// Select composition from shadcn-solidjs, styled with TinySquosh's theme tokens.
export function SelectField<Value extends string>(props: {
  id: string;
  label: string;
  options: readonly SelectOption<Value>[];
  value: Value;
  onChange: (value: Value) => void;
  disabled?: boolean;
  portalMount?: () => HTMLElement;
}) {
  return (
    <Select<SelectOption<Value>>
      id={props.id}
      options={[...props.options]}
      value={props.options.find((option) => option.value === props.value) ?? null}
      optionValue="value"
      optionTextValue="label"
      onChange={(option) => {
        if (option && option.value !== props.value) props.onChange(option.value);
      }}
      disabled={props.disabled}
      disallowEmptySelection
      placement="bottom-start"
      gutter={5}
      fitViewport
      itemComponent={(item) => (
        <Select.Item class="select-option" item={item.item}>
          <div class="select-option-copy">
            <Select.ItemLabel>{item.item.rawValue.label}</Select.ItemLabel>
            <Show when={item.item.rawValue.description}>
              <Select.ItemDescription class="select-option-description">
                {item.item.rawValue.description}
              </Select.ItemDescription>
            </Show>
          </div>
          <Select.ItemIndicator class="select-option-check">
            <Icon name="check" size={16} />
          </Select.ItemIndicator>
        </Select.Item>
      )}
    >
      <Select.Label class="select-label">{props.label}</Select.Label>
      <Select.Trigger class="select-trigger">
        <Select.Value<SelectOption<Value>> class="select-value">
          {(state) => state.selectedOption()?.label}
        </Select.Value>
        <Select.Icon class="select-chevron">
          <Icon name="chevronDown" size={15} />
        </Select.Icon>
      </Select.Trigger>
      <Select.Portal mount={props.portalMount?.()}>
        <Select.Content class="select-content">
          <Select.Listbox class="select-listbox" />
        </Select.Content>
      </Select.Portal>
    </Select>
  );
}
