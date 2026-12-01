package statscc

import (
	"fmt"
	"net/url"
	"reflect"
	"strconv"
	"strings"
	"time"
)

// encodeQuery turns a generated params struct into query values by its form tags: a nil pointer or slice is left
// out, a slice repeats its parameter once per item, as the document's default form style has it, a time is sent in
// RFC 3339, and everything else as its plain text.
func encodeQuery(params any) (url.Values, error) {
	values := url.Values{}
	v := reflect.ValueOf(params)
	if !v.IsValid() || (v.Kind() == reflect.Pointer && v.IsNil()) {
		return values, nil
	}
	v = reflect.Indirect(v)
	if v.Kind() != reflect.Struct {
		return nil, &ConfigError{Message: fmt.Sprintf("query parameters must be a struct, not %s", v.Type())}
	}
	t := v.Type()
	for i := range t.NumField() {
		tag := t.Field(i).Tag.Get("form")
		name, options, _ := strings.Cut(tag, ",")
		if name == "" || name == "-" {
			continue
		}
		omitEmpty := strings.Contains(options, "omitempty")
		if err := addValue(values, name, v.Field(i), omitEmpty); err != nil {
			return nil, err
		}
	}
	return values, nil
}

func addValue(values url.Values, name string, field reflect.Value, omitEmpty bool) error {
	switch field.Kind() {
	case reflect.Pointer:
		if field.IsNil() {
			return nil
		}
		return addValue(values, name, field.Elem(), false)
	case reflect.Slice, reflect.Array:
		for i := range field.Len() {
			if err := addValue(values, name, field.Index(i), false); err != nil {
				return err
			}
		}
		return nil
	default:
	}
	if omitEmpty && field.IsZero() {
		return nil
	}
	text, err := scalar(field)
	if err != nil {
		return fmt.Errorf("query parameter %s: %w", name, err)
	}
	values.Add(name, text)
	return nil
}

func scalar(field reflect.Value) (string, error) {
	if t, ok := field.Interface().(time.Time); ok {
		return t.Format(time.RFC3339), nil
	}
	switch field.Kind() {
	case reflect.String:
		return field.String(), nil
	case reflect.Bool:
		return strconv.FormatBool(field.Bool()), nil
	case reflect.Int, reflect.Int8, reflect.Int16, reflect.Int32, reflect.Int64:
		return strconv.FormatInt(field.Int(), 10), nil
	case reflect.Uint, reflect.Uint8, reflect.Uint16, reflect.Uint32, reflect.Uint64:
		return strconv.FormatUint(field.Uint(), 10), nil
	case reflect.Float32, reflect.Float64:
		return strconv.FormatFloat(field.Float(), 'f', -1, 64), nil
	default:
		return "", &ConfigError{Message: fmt.Sprintf("cannot send a %s in a query", field.Type())}
	}
}
