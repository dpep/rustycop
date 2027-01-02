#---
a.keys.include?(b)
a.values.include?(b)
a&.keys&.include?(b)
a&.keys.include? b
keys.include?(b)
a.keys(1).include?(b)
a.keys.include?(b, c)
a.keys.include?
a.keys.include?(*b)
{ a: 1 }.keys.include?(b) { |c| c }
#--- {"others": {"Style/PreferredHashMethods": {"Enabled": true, "EnforcedStyle": "long"}}}
a.keys.include?(b)
a.values.include?(b)
#--- {"others": {"Style/PreferredHashMethods": {"Enabled": false, "EnforcedStyle": "long"}}}
a.keys.include?(b)
