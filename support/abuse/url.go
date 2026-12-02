package abuse

import (
	"context"
	"errors"
	"fmt"
	"math"
	"net/netip"
	"net/url"
	"strconv"
	"strings"
	"unicode"
	"unicode/utf8"

	"golang.org/x/net/idna"

	"app/services"
)

const MaxURLLength = 2048

const invalidURL = Problem("That doesn't look like a valid URL.")

// hostProfile is UTS #46 as the URL standard applies it: no STD3 rules, so names like my_site.example work...
var hostProfile = idna.New(idna.MapForLookup(), idna.BidiRule(), idna.CheckJoiners(true), idna.Transitional(false),
	idna.StrictDomainName(false), idna.CheckHyphens(false))

var internalSuffixes = []string{".localhost", ".local", ".internal", ".lan", ".home.arpa", ".onion"}

// CheckURL normalizes a URL the way browsers do (WHATWG) and decides whether it may be shortened.
// The error is a Problem holding an English translation key.
func CheckURL(ctx context.Context, raw string) (string, string, error) {
	raw = strings.TrimSpace(raw)
	switch {
	case raw == "":
		return "", "", Problem("Please enter a URL.")
	case len(raw) > MaxURLLength:
		return "", "", Problem("The URL is too long (up to 2,048 characters).")
	case strings.IndexFunc(raw, unicode.IsSpace) >= 0:
		return "", "", Problem("The URL can't contain spaces.")
	}

	candidate := raw
	if !strings.Contains(raw, "://") {
		candidate = "https://" + raw
	}
	link, err := parseURL(candidate)
	if err != nil {
		return "", "", err
	}

	if link.scheme != "http" && link.scheme != "https" {
		return "", "", Problem("Only http:// and https:// URLs can be shortened.")
	}
	if link.hasCredentials {
		return "", "", Problem("URLs containing a username or password can't be shortened.")
	}

	host := strings.ToLower(strings.TrimRight(link.host, "."))
	if link.isInternal(host) {
		return "", "", Problem("This destination can't be shortened.")
	}
	if own := OwnHost(ctx); own != "" && MatchesDomain(host, own) {
		return "", "", Problem("Links on this service are already short.")
	}
	if Blocks(services.From(ctx).Shortener, host) {
		return "", "", Problem("URLs on this domain can't be shortened (including other URL shorteners).")
	}

	return link.String(), host, nil
}

type parsedURL struct {
	scheme         string
	hasCredentials bool
	host           string
	ip             netip.Addr
	port           string
	path           string
	query          *string
	fragment       *string
}

// parseURL follows the WHATWG URL standard closely enough that stored URLs match the Rust app's url crate.
func parseURL(candidate string) (*parsedURL, error) {
	scheme, rest, ok := strings.Cut(candidate, "://")
	if !ok || !validScheme(scheme) {
		return nil, invalidURL
	}
	link := &parsedURL{scheme: strings.ToLower(scheme)}
	special := link.scheme == "http" || link.scheme == "https"
	if special {
		rest = strings.ReplaceAll(rest, `\`, "/")
		rest = strings.TrimLeft(rest, "/")
	}

	if i := strings.IndexByte(rest, '#'); i >= 0 {
		fragment := percentEncode(rest[i+1:], fragmentSet)
		link.fragment = &fragment
		rest = rest[:i]
	}
	if i := strings.IndexByte(rest, '?'); i >= 0 {
		set := querySet
		if special {
			set = specialQuerySet
		}
		query := percentEncode(rest[i+1:], set)
		link.query = &query
		rest = rest[:i]
	}
	authority, path := rest, ""
	if i := strings.IndexByte(rest, '/'); i >= 0 {
		authority, path = rest[:i], rest[i:]
	}

	if i := strings.LastIndexByte(authority, '@'); i >= 0 {
		link.hasCredentials = i > 0 && authority[:i] != ":"
		authority = authority[i+1:]
	}
	if err := link.parseHostPort(authority); err != nil {
		return nil, err
	}
	link.path = normalizePath(path)
	return link, nil
}

func validScheme(scheme string) bool {
	if scheme == "" || !isASCIILetter(scheme[0]) {
		return false
	}
	for i := 1; i < len(scheme); i++ {
		c := scheme[i]
		if !isASCIILetter(c) && !('0' <= c && c <= '9') && c != '+' && c != '-' && c != '.' {
			return false
		}
	}
	return true
}

func isASCIILetter(c byte) bool {
	return ('a' <= c && c <= 'z') || ('A' <= c && c <= 'Z')
}

func (u *parsedURL) parseHostPort(authority string) error {
	host, port := authority, ""
	if strings.HasPrefix(authority, "[") {
		end := strings.IndexByte(authority, ']')
		if end < 0 {
			return invalidURL
		}
		host, port = authority[:end+1], authority[end+1:]
		if port != "" {
			if port[0] != ':' {
				return invalidURL
			}
			port = port[1:]
		}
	} else if i := strings.LastIndexByte(authority, ':'); i >= 0 {
		host, port = authority[:i], authority[i+1:]
	}

	if err := u.parsePort(port); err != nil {
		return err
	}
	if host == "" {
		return invalidURL
	}

	if strings.HasPrefix(host, "[") {
		ip, err := netip.ParseAddr(strings.Trim(host, "[]"))
		if err != nil || !ip.Is6() || ip.Zone() != "" {
			return invalidURL
		}
		u.ip, u.host = ip, formatIPv6(ip)
		return nil
	}

	decoded, err := url.PathUnescape(host)
	if err != nil || !utf8.ValidString(decoded) {
		return invalidURL
	}
	ascii, err := hostProfile.ToASCII(decoded)
	if err != nil || ascii == "" || strings.ContainsAny(ascii, " #%/:<>?@[\\]^|") {
		return invalidURL
	}
	ascii = strings.ToLower(ascii)
	if endsInNumber(ascii) {
		ip, ok := parseIPv4(ascii)
		if !ok {
			return invalidURL
		}
		u.ip, u.host = ip, ip.String()
		return nil
	}
	u.host = ascii
	return nil
}

func (u *parsedURL) parsePort(port string) error {
	if port == "" {
		return nil
	}
	for _, c := range port {
		if c < '0' || c > '9' {
			return invalidURL
		}
	}
	n, err := strconv.ParseUint(port, 10, 16)
	if err != nil {
		return invalidURL
	}
	if (u.scheme == "http" && n == 80) || (u.scheme == "https" && n == 443) {
		return nil
	}
	u.port = strconv.FormatUint(n, 10)
	return nil
}

func (u *parsedURL) isInternal(host string) bool {
	if u.ip.IsValid() {
		return isInternalIP(u.ip)
	}
	if !strings.Contains(host, ".") || host == "localhost" {
		return true
	}
	for _, suffix := range internalSuffixes {
		if strings.HasSuffix(host, suffix) {
			return true
		}
	}
	return false
}

func (u *parsedURL) String() string {
	var b strings.Builder
	b.WriteString(u.scheme + "://" + u.host)
	if u.port != "" {
		b.WriteString(":" + u.port)
	}
	b.WriteString(u.path)
	if u.query != nil {
		b.WriteString("?" + *u.query)
	}
	if u.fragment != nil {
		b.WriteString("#" + *u.fragment)
	}
	return b.String()
}

func isInternalIP(ip netip.Addr) bool {
	if ip.Is4In6() {
		return isInternalIP(ip.Unmap())
	}
	if ip.Is4() {
		b := ip.As4()
		return ip.IsPrivate() || ip.IsLoopback() || ip.IsLinkLocalUnicast() || ip.IsUnspecified() ||
			b == [4]byte{255, 255, 255, 255} ||
			(b[0] == 192 && b[1] == 0 && b[2] == 2) ||
			(b[0] == 198 && b[1] == 51 && b[2] == 100) ||
			(b[0] == 203 && b[1] == 0 && b[2] == 113) ||
			(b[0] == 100 && b[1]&0b1100_0000 == 64)
	}
	b := ip.As16()
	first := uint16(b[0])<<8 | uint16(b[1])
	return ip.IsLoopback() || ip.IsUnspecified() || first&0xfe00 == 0xfc00 || first&0xffc0 == 0xfe80
}

// endsInNumber is the WHATWG test for a host that must be read as an IPv4 address, such as 0x7f.1...
func endsInNumber(host string) bool {
	parts := strings.Split(host, ".")
	if parts[len(parts)-1] == "" {
		if len(parts) == 1 {
			return false
		}
		parts = parts[:len(parts)-1]
	}
	last := parts[len(parts)-1]
	if last != "" && strings.Trim(last, "0123456789") == "" {
		return true
	}
	_, ok := ipv4Number(last)
	return ok
}

func parseIPv4(host string) (netip.Addr, bool) {
	parts := strings.Split(host, ".")
	if parts[len(parts)-1] == "" && len(parts) > 1 {
		parts = parts[:len(parts)-1]
	}
	if len(parts) > 4 {
		return netip.Addr{}, false
	}
	numbers := make([]uint64, len(parts))
	for i, part := range parts {
		n, ok := ipv4Number(part)
		if !ok {
			return netip.Addr{}, false
		}
		numbers[i] = n
	}
	for _, n := range numbers[:len(numbers)-1] {
		if n > 255 {
			return netip.Addr{}, false
		}
	}
	last := numbers[len(numbers)-1]
	if last >= 1<<(8*(5-len(numbers))) {
		return netip.Addr{}, false
	}
	ipv4 := last
	for i, n := range numbers[:len(numbers)-1] {
		ipv4 += n << (8 * (3 - i))
	}
	return netip.AddrFrom4([4]byte{byte(ipv4 >> 24), byte(ipv4 >> 16), byte(ipv4 >> 8), byte(ipv4)}), true
}

func ipv4Number(part string) (uint64, bool) {
	if part == "" {
		return 0, false
	}
	base := 10
	switch {
	case len(part) >= 2 && (part[:2] == "0x" || part[:2] == "0X"):
		part, base = part[2:], 16
	case len(part) >= 2 && part[0] == '0':
		part, base = part[1:], 8
	}
	if part == "" {
		return 0, true
	}
	n, err := strconv.ParseUint(part, base, 64)
	if errors.Is(err, strconv.ErrRange) {
		return math.MaxUint64, true
	}
	return n, err == nil
}

// formatIPv6 writes an address as the URL standard does: lowercase, the longest run of zero groups compressed.
func formatIPv6(ip netip.Addr) string {
	b := ip.As16()
	var groups [8]uint16
	for i := range groups {
		groups[i] = uint16(b[2*i])<<8 | uint16(b[2*i+1])
	}
	start, length := -1, 1
	for i := 0; i < 8; {
		if groups[i] != 0 {
			i++
			continue
		}
		j := i
		for j < 8 && groups[j] == 0 {
			j++
		}
		if j-i > length {
			start, length = i, j-i
		}
		i = j
	}

	var out strings.Builder
	out.WriteByte('[')
	for i := 0; i < 8; i++ {
		if i == start {
			out.WriteString("::")
			i += length - 1
			continue
		}
		if out.Len() > 1 && !strings.HasSuffix(out.String(), ":") {
			out.WriteByte(':')
		}
		fmt.Fprintf(&out, "%x", groups[i])
	}
	out.WriteByte(']')
	return out.String()
}

func normalizePath(path string) string {
	segments := strings.Split(strings.TrimPrefix(path, "/"), "/")
	var out []string
	for i, segment := range segments {
		last := i == len(segments)-1
		switch strings.ToLower(segment) {
		case "..", ".%2e", "%2e.", "%2e%2e":
			if len(out) > 0 {
				out = out[:len(out)-1]
			}
			if last {
				out = append(out, "")
			}
		case ".", "%2e":
			if last {
				out = append(out, "")
			}
		default:
			out = append(out, percentEncode(segment, pathSet))
		}
	}
	return "/" + strings.Join(out, "/")
}

const (
	fragmentSet     = " \"<>`"
	querySet        = " \"#<>"
	specialQuerySet = " \"#<>'"
	pathSet         = " \"#<>?`{}"
)

// percentEncode encodes controls, non-ASCII and the set's characters, leaving existing escapes as they are.
func percentEncode(text, set string) string {
	var b strings.Builder
	for i := 0; i < len(text); i++ {
		c := text[i]
		if c < 0x20 || c > 0x7e || strings.IndexByte(set, c) >= 0 {
			fmt.Fprintf(&b, "%%%02X", c)
			continue
		}
		b.WriteByte(c)
	}
	return b.String()
}
