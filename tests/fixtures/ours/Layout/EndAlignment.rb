#--- {"why":"Wide characters, and ends on their own."}
日本 = if a
end
日本 = if a
      end
"日本"; if a
       end
"日本"; if a
      end
foo(case a
    when b
end)
foo case a
when b
end
foo(1, case a
in b
end)
class A
  end
class << self
  end
module A
  end
	while a
		b
		end
until a do b
 end
foo while a do
  end
for a in b
  end
if a then b end
x = (if a
  end)
#--- {"config":{"EnforcedStyleAlignWith":"variable"}}
日本 = if a
     end
日本 = if a
end
a.b = if c
      end
a ||= case b
      when c
      end
a = b + if c
        end
a = (if b
     end)
a = [if b
     end]
a = b || if c
         end
a = if b
    end.c
a = if b
    end && c
foo(case a
    when b
    end)
foo case a
    when b
    end
foo(if a
    end)
a =
  if b
  end
a = b = if c
        end
a, b = if c
       end
a << if b
     end
a = while b
    end
a = foo(1) do
  if b
      end
end
a = if b
    end.c do |d|
  e
end
a = foo(if b
        end) { c }
@a += if b
      end
A = class << self
    end
a.b(c) + if d
         end
x = y(z = if a
          end)
#--- {"config":{"EnforcedStyleAlignWith":"start_of_line"}}
日本 = if a
     end
  foo; if a
       end
a + if b
end
a = (b ||
  if c
  end)
#--- {"why":"The styles that fit, for a todo file."}
if a
end
#--- {"config":{"EnforcedStyleAlignWith":"variable"}}
a = if b
    end
#--- {"config":{"EnforcedStyleAlignWith":"start_of_line"}}
  a = if b
      end
#--- {"why":"A case that isn't the last argument.","config":{"EnforcedStyleAlignWith":"variable"}}
日本(case a
   when b
   end, 1)
foo(1, case a
  when b
end, 2)
foo(if a
    end, 1)
a = foo(case b
  in c
  end, 1)
