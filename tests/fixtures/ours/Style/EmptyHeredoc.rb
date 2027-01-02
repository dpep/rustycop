#--- {"source": "a = <<~A\nA"}
#--- {"source": "a = <<A\nA\nb"}
#--- {"source": "a = <<-A\n  A\nb"}
#--- {"source": "a = <<~`A`\nA"}
#--- {"source": "a = <<~'A'\nA"}
#--- {"source": "a = <<~A\n\nA"}
#--- {"source": "a = <<~A\n  \nA"}
#--- {"source": "a(<<~A, <<~B)\nA\nB"}
#--- {"source": "a(<<~A, <<~B)\n  1\nA\nB"}
#--- {"source": "<<~A.b\nA\nc"}
#--- {"source": "a(<<~A)\nA\n\n  # b"}
#--- {"source": "<<~A # b\nA"}
#--- {"source": "\"#{<<~A}\"\nA"}
#--- {"source": "<<~A \"b\"\nA"}
#--- {"source": "<<~A\n#{<<~B}\nB\nA"}
#--- {"source": "<<~\"A B\"\nA B"}
#--- {"source": "<<~A\nA", "others": {"Style/StringLiterals": {"Enabled": true, "EnforcedStyle": "double_quotes"}}}
#--- {"source": "<<~A\nA", "others": {"Style/StringLiterals": {"Enabled": false, "EnforcedStyle": "double_quotes"}}}
