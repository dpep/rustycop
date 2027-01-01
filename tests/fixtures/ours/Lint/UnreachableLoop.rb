#---
while é
  a
  break
end
a.each_é { return }
a.é { return }
a.each { b.raise }
loop { ::Kernel.exit! }
begin
  break
end until a
for a in b
  (break)
end
#--- {"why":"What may go on."}
while a
  next
  break
end
while a
  b { next }
  break
end
while a
  b.each { next }
  break
end
while a
  while b do next end
  break
end
while a
  b { } if c and redo
  break
end
while a
  break c || next
end
while a
  break (c || next) || d
end
#--- {"ruby":"3.4","why":"All branches."}
a.each do
  if é
    break
  else
    begin
      next if b
      raise
    end
  end
end
a.each { b ? break : (c; raise) }
a.each { return unless b }
a.each { case b when 1 then break else raise end }
a.each { case b when 1 then c when 2 then raise else raise end }
a.each { case b when 1 then break end }
a.each { case b; in 1 then break else raise end }
a.each { case b; in 1 then break else end }
a.each { case b when 1 then else raise end }
#--- {"config":{"AllowedPatterns":["é"]}}
é.each { break }
a.each { break }
while a
  é.each { next }
  break
end
