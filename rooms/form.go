package rooms

import (
	"strings"

	"go.laravel.com/web"
)

// Form is how room forms post, since each plugin has fields of its own: values as f[name], lists as l[name][].
type Form struct {
	F map[string]*string   `json:"f"`
	L map[string][]*string `json:"l"`
}

// ReadInput binds a room form. Blank fields and list items are left out.
func ReadInput(r *web.Request) (Input, error) {
	form, err := r.Bind[Form]()
	if err != nil {
		return Input{}, err
	}
	in := Input{Fields: map[string]string{}, Lists: map[string][]string{}}
	for name, value := range form.F {
		if value != nil {
			if text := strings.TrimSpace(*value); text != "" {
				in.Fields[name] = text
			}
		}
	}
	for name, values := range form.L {
		for _, value := range values {
			if value != nil {
				if text := strings.TrimSpace(*value); text != "" {
					in.Lists[name] = append(in.Lists[name], text)
				}
			}
		}
	}
	return in, nil
}
