#---
# Three levels, then four, which are reported once from the outside.
if a
  while b
    case c
    when 1
      until d
        if e
          f
        end
      end
      for g in h do i end
    end
  end
end
#--- {"config": {"Max": 1}}
if a
  b if c
  b while c
  b ? c : d
  if c then d end
elsif c
  if d then e end
else
  begin; e; rescue; f; end
  begin; e; end while f
  begin; e; end until f
  case b; in 1 then c end
end
if a then b end
#--- {"config": {"Max": 1, "CountModifierForms": true}}
if a
  b if c
  b while c
  b unless c
end
#--- {"config": {"Max": 1, "CountBlocks": true}}
foo { bar { baz } }
foo { bar { _1 } }
foo do if a then b end end
-> { foo { it } }
#--- {"config": {"Max": 1}}
foo { if a then bar { baz } end }
foo { if a then bar { if b then c end } end }
#--- {"config": {"Max": 0}}
if a then b end
a if b
#--- {"why": "A limit may be written with a fraction.", "config": {"Max": 1.5}, "source": "if a\n  if b\n    c\n  end\nend\n"}
