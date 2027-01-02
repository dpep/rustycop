#--- {"source": "\"#{a ? '' : b}#{a ? b : nil}#{a ? '' : nil}#{a ? nil : ''}\"\n"}
#--- {"source": "\"#{if a then '' end}#{if a then b else '' end}#{unless a then '' else b end}#{unless a then b else '' end}\"\n"}
#--- {"source": ":\"#{a ? '' : b}\"\n/#{a ? '' : b}/\n`#{a ? '' : b}`\n%W[#{a ? '' : b}]\n<<A\n#{a ? '' : b}\nA\n"}
#--- {"source": "\"#{\"#{a ? '' : b}\" ? '' : c}\"\n\"#{a ? \"#{b ? '' : c}\" : ''}\"\n"}
#--- {"source": "\"#{a; b ? '' : c}#{(b ? '' : c)}#{b ? '' : c; d}#{d(b ? '' : c)}\"\n"}
#--- {"source": "\"#{a ? '' : b(\n1)}#{a ? c(\n1) : ''}\"\n"}
#--- {"source": "\"#{if a then '' elsif b then 1 end}#{if a then 1 elsif b then '' else 2 end}\"\n"}
#--- {"source": "\"#{'' if a}#{b if a}#{'' ? '' : 1}#{a ? '' '' : 1}#{a ? \"\" : b}\"\n"}
#--- {"source": "\"#{a ? '' : <<~A}\"\n  a\nA\n"}
#--- {"source": "def z = \"#{a if b}#{a unless b}#{a ? b : ''}#{a b if c}#{a.b c, d  unless e}#{a() if b}#{a + b if c}#{a.b = c if d}#{yield a if b}#{a&.b c if d}#{super(a) if b}#{defined? a if b}\"\n", "config": {"EnforcedStyle": "ternary"}}
#--- {"source": "\"#{\"#{a if b}\" if c}#{a if \"#{b if c}\"}#{a if b ? \"#{c if d}\" : 1}\"\n", "config": {"EnforcedStyle": "ternary"}}
#--- {"source": "\"#{a; b if c}#{(a if b)}#{a while b}\"\n/#{a if b}/\n", "config": {"EnforcedStyle": "ternary"}}
#--- {"source": "\"#{a *b if c}#{a b do end if c}#{a :b, c: 1 if d}#{a \\\n b if c}\"\n", "config": {"EnforcedStyle": "ternary"}}
