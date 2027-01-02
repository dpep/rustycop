#--- {"source": "ENV['a']"}
#--- {"source": "::ENV['a']"}
#--- {"source": "A::ENV['a']"}
#--- {"source": "ENV[a]"}
#--- {"source": "ENV['a', 'b']"}
#--- {"source": "ENV[]"}
#--- {"source": "ENV&.[]('a')"}
#--- {"source": "ENV.[]('a')"}
#--- {"source": "ENV['a'].b"}
#--- {"source": "ENV['a']&.b"}
#--- {"source": "ENV['a']::b"}
#--- {"source": "ENV['a'] + 1"}
#--- {"source": "1 + ENV['a']"}
#--- {"source": "!ENV['a']"}
#--- {"source": "not ENV['a']"}
#--- {"source": "ENV['a'] == 1"}
#--- {"source": "1 == ENV['a']"}
#--- {"source": "ENV['a'] <=> 1"}
#--- {"source": "ENV['a'] =~ 1"}
#--- {"source": "ENV['a'] = 1"}
#--- {"source": "ENV['a'] ||= 1"}
#--- {"source": "ENV['a'] &&= 1"}
#--- {"source": "ENV['a'] += 1"}
#--- {"source": "b = ENV['a']"}
#--- {"source": "b ||= ENV['a']"}
#--- {"source": "ENV['a'] || b"}
#--- {"source": "b || ENV['a']"}
#--- {"source": "b || ENV['a'] || c"}
#--- {"source": "b || (ENV['a'] || c)"}
#--- {"source": "ENV['a'] or b"}
#--- {"source": "ENV['a'] && b"}
#--- {"source": "b(ENV['a'])"}
#--- {"source": "b.c(ENV['a'])"}
#--- {"source": "b(*ENV['a'])"}
#--- {"source": "b[ENV['a']]"}
#--- {"source": "ENV[ENV['a']]"}
#--- {"source": "ENV['a'][1]"}
#--- {"source": "ENV['a'][1] = 2"}
#--- {"source": "\"#{ENV['a']}\""}
#--- {"source": "b if ENV['a']"}
#--- {"source": "b unless ENV['a']"}
#--- {"source": "b while ENV['a']"}
#--- {"source": "ENV['a'] if b"}
#--- {"source": "ENV['a'] if ENV['a']"}
#--- {"source": "ENV['b'] if ENV['a']"}
#--- {"source": "ENV['a'] if !ENV['a']"}
#--- {"source": "ENV['a'] if ENV['a'] == 1"}
#--- {"source": "ENV['a'] if 1 == ENV['a']"}
#--- {"source": "ENV['a'] if ENV['a'].b?"}
#--- {"source": "ENV['a'] if b?(ENV['a'])"}
#--- {"source": "ENV['a'] if b(ENV['a'])"}
#--- {"source": "ENV['a'] if ENV.key?('a')"}
#--- {"source": "ENV['a'] if ENV.b('a')"}
#--- {"source": "ENV['a'] if b && ENV['a']"}
#--- {"source": "ENV['a'] if b && c && ENV['a']"}
#--- {"source": "ENV['a'] if (ENV['a'])"}
#--- {"source": "ENV['a'] if b = ENV['a']"}
#--- {"source": "ENV['a'] if b.c = ENV['a']"}
#--- {"source": "ENV['a'] if ENV['a'] = 1"}
#--- {"source": "ENV['a'] if ENV['b'] = 'a'"}
#--- {"source": "ENV['a'] if ENV.b = 'a'"}
#--- {"source": "ENV['a'] ? ENV['a'] : 1"}
#--- {"source": "if b\n  ENV['a']\nelsif ENV['a']\n  c\nend"}
#--- {"source": "if ENV['a']\n  c { ENV['a'] }\nend"}
#--- {"source": "if ENV['a']\n  if b\n    ENV['a']\n  end\nend"}
#--- {"source": "case ENV['a']\nwhen 1\nend"}
#--- {"source": "ENV['a'] { }"}
#--- {"source": "ENV['a'],  b = 1"}
#--- {"source": "ENV['a']::B = 1"}
#--- {"source": "b.c = ENV['a']"}
#--- {"source": "b(&ENV['a'])"}
#--- {"source": "[ENV['a']]"}
#--- {"source": "{a: ENV['a']}"}
#--- {"source": "!b(ENV['a'])"}
#--- {"source": "ENV['a'].b = 1"}
#--- {"source": "ENV['a']\n  .b"}
#--- {"source": "ENV['é']"}
#--- {"source": "ENV['a'] !~ 1"}
#--- {"source": "ENV['a'] ? 1 : 2"}
#--- {"source": "ENV"}
#--- {"source": "ENV['a']", "config": {"AllowedVariables": ["a"], "DefaultToNil": false}}
#--- {"source": "ENV['b']", "config": {"AllowedVariables": ["a"], "DefaultToNil": false}}
#--- {"source": "ENV[:a]", "config": {"AllowedVariables": ["a"], "DefaultToNil": false}}
#--- {"source": "ENV[\"a\"]", "config": {"AllowedVariables": ["a"], "DefaultToNil": false}}
#--- {"source": "ENV['a' 'b']", "config": {"AllowedVariables": ["a"], "DefaultToNil": false}}
