#--- {"config":{"SingleLineConditionsOnly":false,"IncludeTernaryExpressions":true},"others":{"Layout/EndAlignment":{"Enabled":true,"EnforcedStyleAlignWith":"keyword"}}}
if a
  日本 = 1
else
  日本 = "é"
end
if a
  b
  c = 1
elsif d
  c = 2
else
  c = 3, 4
end
if a
  c = 3, 4
elsif b
  c = 3, 4
else
  c = 1
end
case a
when b then c += 1
else c += 2
end
case a
in b then c ||= 1
else c ||= 2
end
if a
  b.c = 1
else
  b.c = 2
end
if a
  b&.c = 1
else
  b&.c = 2
end
if a
  b[1, 2] = 1
else
  b[1,2] = 2
end
if a
  b << 1
else
  b << 2
end
if a
  b == 1
else
  b == 2
end
if a
  A::B = 1
else
  A::B = 2
end
if a
  ::B = 1
else
  ::B = 2
end
if a
  b, c = 1
else
  b, c = 1
end
if a
  b = 1
else
  c = 1
end
if a
  b = 1
else
  b += 1
end
if a
  b = 1
end
unless a
  @b = 1
else
  @b = 2
end
a ? b = 1 : b = 2
a ? b[1] = 1 : b[1] = 2
a ? b << 1 : b << 2
a ? b && c : b && c
if a
  b < c
else
  b < c
end
if a
  b += <<~A
    a
  A
else
  b += 1
end
#--- {"why":"The defaults."}
if a
  b
  c = 1
else
  c = 2
end
a ? b = 1 : b = 2
if a
  (b = 1)
else
  b = 1
end
#--- {"why":"The longest line may be 20 characters.","others":{"Layout/LineLength":{"Enabled":true,"Max":20}}}
if 日本日本日本日本日
  日 = 1
else
  日 = 2
end
if 日本日本日本日本日本
  日本 = 1
else
  日本 = 2
end
if a
  b.c = 1234567890
else
  b.c = 1
end
if a
  b.c=12345678901234
else
  b.c=1
end
if a
  b.c=123456789012345
else
  b.c=1
end
#--- {"why":"No limit.","others":{"Layout/LineLength":{"Enabled":false,"Max":20},"Layout/EndAlignment":{"Enabled":true,"EnforcedStyleAlignWith":"variable"}}}
if aaaaaaaaaaaaaaaaaaaaaaaaaaaa
  b = 1
else
  b = 2
end
#--- {"config":{"EnforcedStyle":"assign_inside_condition","IncludeTernaryExpressions":true}}
日本 = if a
       "é"
     elsif b
       2
     else
       3
     end
日本 = if a
  "é"
else
  3
end
a += case b
     when c
       1
     when d then 2
     else
       3
     end
a = case b
    in c
      1
    else
      2
    end
a << if b
       1
     else
       2
     end
a.b = if c then 1 else 2 end
a[1] = (if b
  1
else
  2
end)
a = b ? 1 : 2
a = (b ? 1 : 2)
a.b = b ? "é" : 2
a = (b ? 1 : 2) ? 3 : 4
a = if (b ? c : d)
      1
    else
      2
    end
a == if b
       1
     else
       2
     end
a, b = if c
         1
       else
         2
       end
a = if b
      1
    end
a = unless b
      1
    end
a = if b
      c = if d
            1
          else
            2
          end
    else
      3
    end
a = if b
      "é#{c}
      d"
    else
      2
    end
a ||= if b
        1
      else
      end
a = if b
      c
      1
    else
      2
    end
a = b = if c
          1
        else
          2
        end
@a ||= (b ? 1 : 2)
for a in if b then c else d end do end
begin
rescue => a
end
	a = if b
	      1
	    else
	      2
	    end
#--- {"config":{"EnforcedStyle":"assign_inside_condition","SingleLineConditionsOnly":false}}
a = if b
      c
      1
    else
      2
    end
a = b ? 1 : 2
  a = case b
      when c
        d
        1
      else
        2
  end
#--- {"why":"Lists, with and without brackets."}
if a
  b = 1, 2
else
  b = 3
end
if a
  b = 1
else
  b = [2, 3]
end
#--- {"others":{"Layout/LineLength":{"Enabled":true,"Max":22}}}
if 日本日本日 then b = 1
else b = 2
end
if 日本日本日本日本 then b = 1
else b = 2
end
if 日本日本日本日本日 then b = 1
else b = 2
end
#--- {"why":"Keywords to the left of the assignment, and a block without parameters.","config":{"EnforcedStyle":"assign_inside_condition"}}
    a = if b
          1
  else
          2
  end
    a = case b
  when 1
          1
    else
          2
    end
a = if b
      foo { 1 }
    else
      foo() { |日| }
    end
