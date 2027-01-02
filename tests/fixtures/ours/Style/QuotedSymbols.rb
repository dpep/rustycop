#--- {"source": ":\"a\"", "config": {"EnforcedStyle": "same_as_string_literals"}, "others": {"Style/StringLiterals": {"Enabled": true, "EnforcedStyle": "single_quotes"}}}
#--- {"source": ":\"a b\"", "config": {"EnforcedStyle": "same_as_string_literals"}, "others": {"Style/StringLiterals": {"Enabled": true, "EnforcedStyle": "single_quotes"}}}
#--- {"source": ":'a'", "config": {"EnforcedStyle": "same_as_string_literals"}, "others": {"Style/StringLiterals": {"Enabled": true, "EnforcedStyle": "single_quotes"}}}
#--- {"source": ":\"a'b\"", "config": {"EnforcedStyle": "same_as_string_literals"}, "others": {"Style/StringLiterals": {"Enabled": true, "EnforcedStyle": "single_quotes"}}}
#--- {"source": ":\"a\\nb\"", "config": {"EnforcedStyle": "same_as_string_literals"}, "others": {"Style/StringLiterals": {"Enabled": true, "EnforcedStyle": "single_quotes"}}}
#--- {"source": ":\"a\\\\b\"", "config": {"EnforcedStyle": "same_as_string_literals"}, "others": {"Style/StringLiterals": {"Enabled": true, "EnforcedStyle": "single_quotes"}}}
#--- {"source": ":\"a\\\"b\"", "config": {"EnforcedStyle": "same_as_string_literals"}, "others": {"Style/StringLiterals": {"Enabled": true, "EnforcedStyle": "single_quotes"}}}
#--- {"source": "{\"a\": 1}", "config": {"EnforcedStyle": "same_as_string_literals"}, "others": {"Style/StringLiterals": {"Enabled": true, "EnforcedStyle": "single_quotes"}}}
#--- {"source": "{'a': 1}", "config": {"EnforcedStyle": "same_as_string_literals"}, "others": {"Style/StringLiterals": {"Enabled": true, "EnforcedStyle": "single_quotes"}}}
#--- {"source": "{\"a\": :\"a\"}", "config": {"EnforcedStyle": "same_as_string_literals"}, "others": {"Style/StringLiterals": {"Enabled": true, "EnforcedStyle": "single_quotes"}}}
#--- {"source": "{\"a b\": :\"a b\", c: :\"c\"}", "config": {"EnforcedStyle": "same_as_string_literals"}, "others": {"Style/StringLiterals": {"Enabled": true, "EnforcedStyle": "single_quotes"}}}
#--- {"source": "{:\"a\" => :\"a\"}", "config": {"EnforcedStyle": "same_as_string_literals"}, "others": {"Style/StringLiterals": {"Enabled": true, "EnforcedStyle": "single_quotes"}}}
#--- {"source": "%i['a' \"b\" 'é']", "config": {"EnforcedStyle": "same_as_string_literals"}, "others": {"Style/StringLiterals": {"Enabled": true, "EnforcedStyle": "single_quotes"}}}
#--- {"source": "%i[\"a b\"]", "config": {"EnforcedStyle": "same_as_string_literals"}, "others": {"Style/StringLiterals": {"Enabled": true, "EnforcedStyle": "single_quotes"}}}
#--- {"source": ":\"\"", "config": {"EnforcedStyle": "same_as_string_literals"}, "others": {"Style/StringLiterals": {"Enabled": true, "EnforcedStyle": "single_quotes"}}}
#--- {"source": ":''", "config": {"EnforcedStyle": "same_as_string_literals"}, "others": {"Style/StringLiterals": {"Enabled": true, "EnforcedStyle": "single_quotes"}}}
#--- {"source": "{\"é\": 1}", "config": {"EnforcedStyle": "same_as_string_literals"}, "others": {"Style/StringLiterals": {"Enabled": true, "EnforcedStyle": "single_quotes"}}}
#--- {"source": ":\"é\"", "config": {"EnforcedStyle": "same_as_string_literals"}, "others": {"Style/StringLiterals": {"Enabled": true, "EnforcedStyle": "single_quotes"}}}
#--- {"source": "%s(a)", "config": {"EnforcedStyle": "same_as_string_literals"}, "others": {"Style/StringLiterals": {"Enabled": true, "EnforcedStyle": "single_quotes"}}}
#--- {"source": ":\"#{a}\"", "config": {"EnforcedStyle": "same_as_string_literals"}, "others": {"Style/StringLiterals": {"Enabled": true, "EnforcedStyle": "single_quotes"}}}
#--- {"source": ":\"\\#{a}\"", "config": {"EnforcedStyle": "same_as_string_literals"}, "others": {"Style/StringLiterals": {"Enabled": true, "EnforcedStyle": "single_quotes"}}}
#--- {"source": "alias :\"a\" :\"b\"", "config": {"EnforcedStyle": "same_as_string_literals"}, "others": {"Style/StringLiterals": {"Enabled": true, "EnforcedStyle": "single_quotes"}}}
#--- {"source": "undef :\"a\"", "config": {"EnforcedStyle": "same_as_string_literals"}, "others": {"Style/StringLiterals": {"Enabled": true, "EnforcedStyle": "single_quotes"}}}
#--- {"source": "a \"b\": 1", "config": {"EnforcedStyle": "same_as_string_literals"}, "others": {"Style/StringLiterals": {"Enabled": true, "EnforcedStyle": "single_quotes"}}}
#--- {"source": "{\"a'b\": 1}", "config": {"EnforcedStyle": "same_as_string_literals"}, "others": {"Style/StringLiterals": {"Enabled": true, "EnforcedStyle": "single_quotes"}}}
#--- {"source": ":\"a\nb\"", "config": {"EnforcedStyle": "same_as_string_literals"}, "others": {"Style/StringLiterals": {"Enabled": true, "EnforcedStyle": "single_quotes"}}}
#--- {"source": ":\"\\u00e9\"", "config": {"EnforcedStyle": "same_as_string_literals"}, "others": {"Style/StringLiterals": {"Enabled": true, "EnforcedStyle": "single_quotes"}}}
#--- {"source": ":\"a\\'b\"", "config": {"EnforcedStyle": "same_as_string_literals"}, "others": {"Style/StringLiterals": {"Enabled": true, "EnforcedStyle": "single_quotes"}}}
#--- {"source": "case a\nin {\"b\": 1}\nend", "config": {"EnforcedStyle": "same_as_string_literals"}, "others": {"Style/StringLiterals": {"Enabled": true, "EnforcedStyle": "single_quotes"}}}
#--- {"source": ":'a'", "config": {"EnforcedStyle": "double_quotes"}}
#--- {"source": ":'a\"b'", "config": {"EnforcedStyle": "double_quotes"}}
#--- {"source": ":'a\\nb'", "config": {"EnforcedStyle": "double_quotes"}}
#--- {"source": ":'a\\\\b'", "config": {"EnforcedStyle": "double_quotes"}}
#--- {"source": ":'a\\'b'", "config": {"EnforcedStyle": "double_quotes"}}
#--- {"source": ":'#{a}'", "config": {"EnforcedStyle": "double_quotes"}}
#--- {"source": ":'#a'", "config": {"EnforcedStyle": "double_quotes"}}
#--- {"source": ":\"a\"", "config": {"EnforcedStyle": "double_quotes"}}
#--- {"source": "{'a': 1}", "config": {"EnforcedStyle": "double_quotes"}}
#--- {"source": "{'a': :'a'}", "config": {"EnforcedStyle": "double_quotes"}}
#--- {"source": ":'\\x'", "config": {"EnforcedStyle": "double_quotes"}}
#--- {"source": ":'\\1'", "config": {"EnforcedStyle": "double_quotes"}}
#--- {"source": ":'\\y'", "config": {"EnforcedStyle": "double_quotes"}}
#--- {"source": ":'é'", "config": {"EnforcedStyle": "double_quotes"}}
#--- {"source": ":'\\\\n'", "config": {"EnforcedStyle": "double_quotes"}}
#--- {"source": ":'a\nb'", "config": {"EnforcedStyle": "double_quotes"}}
#--- {"source": "%i['a']", "config": {"EnforcedStyle": "double_quotes"}}
#--- {"source": ":'\\''", "config": {"EnforcedStyle": "double_quotes"}}
#--- {"source": ":'a\\\"'", "config": {"EnforcedStyle": "double_quotes"}}
#--- {"source": ":'a'", "config": {"EnforcedStyle": "same_as_string_literals"}, "others": {"Style/StringLiterals": {"Enabled": true, "EnforcedStyle": "double_quotes"}}}
#--- {"source": ":\"a\"", "config": {"EnforcedStyle": "same_as_string_literals"}, "others": {"Style/StringLiterals": {"Enabled": true, "EnforcedStyle": "double_quotes"}}}
#--- {"source": ":'a'", "config": {"EnforcedStyle": "same_as_string_literals"}, "others": {"Style/StringLiterals": {"Enabled": false, "EnforcedStyle": "double_quotes"}}}
#--- {"source": ":\"a\"", "config": {"EnforcedStyle": "same_as_string_literals"}, "others": {"Style/StringLiterals": {"Enabled": false, "EnforcedStyle": "double_quotes"}}}
