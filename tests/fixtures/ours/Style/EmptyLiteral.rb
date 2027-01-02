#--- {"source": "Array.new { Array.new }\nArray.new { Array.new([]) }\nArray.new { Hash.new }\nHash.new { String.new }\n::Hash.new { Hash.new }\nHash.new { _1 }\nHash.new { it }\n"}
#--- {"source": "Array()\nArray[]\nHash[1]\nArray.Array\n::Array[]\nA::Array.new\nArray&.new\nself.Array([])\nArray([1])\nArray([], 1)\nArray.new([], 1)\n"}
#--- {"source": "a Hash.new\na Hash.new, é, &b\na.b = Hash.new\na[Hash.new]\na << Hash.new\na.<< Hash.new\nsuper Hash.new, 1\ndef c = yield(Hash.new)\nreturn Hash.new\na(Hash.new)\na 1, Hash.new\na.b Hash.new do end\na \\\n  Hash.new\n"}
#--- {"source": "String.new\n::String.new\nString.new('')\nString.new { a }\n"}
#--- {"source": "# frozen_string_literal: false\nString.new\n", "others": {"Style/FrozenStringLiteralComment": {"Enabled": true}, "Style/StringLiterals": {"Enabled": true, "EnforcedStyle": "double_quotes"}}}
#--- {"source": "# frozen_string_literal: true\nString.new\n", "others": {"Style/FrozenStringLiteralComment": {"Enabled": true}, "Style/StringLiterals": {"Enabled": true, "EnforcedStyle": "double_quotes"}}}
#--- {"source": "# frozen_string_literal: true\n# frozen_string_literal: false\nString.new\n", "others": {"Style/FrozenStringLiteralComment": {"Enabled": true}, "Style/StringLiterals": {"Enabled": true, "EnforcedStyle": "double_quotes"}}}
#--- {"source": "# frozen_string_literal: a\nString.new\n", "others": {"Style/FrozenStringLiteralComment": {"Enabled": true}, "Style/StringLiterals": {"Enabled": true, "EnforcedStyle": "double_quotes"}}}
#--- {"source": "String.new\n", "others": {"Style/StringLiterals": {"Enabled": false, "EnforcedStyle": "double_quotes"}}}
#--- {"source": "a::==Hash.new\na.== Hash.new\na == Hash.new\na::b Hash.new\n"}
