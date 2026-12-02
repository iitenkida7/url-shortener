// Package plugins holds one file per plugin and registers them with package rooms.
package plugins

import "app/rooms"

func init() {
	rooms.Plugins = []rooms.Plugin{}
}
