#---
def a
  return
  1
  2
end

def a
  return if b
  1
end

def a
  raise "x"
  1
end

def a
  1
  return
end

def a
  begin
    return
  end
  1
end

def a
  begin
    1
    return
    2
  end
  3
end

def a
  (return; 1)
  2
end
#---
loop do
  next
  1
end
loop do
  break
  1
end
loop do
  redo
  1
end
begin
  a
rescue
  retry
  1
end
#---
def a
  Kernel.raise
  1
end

def a
  ::Kernel.exit!
  1
end

def a
  foo.exit
  1
end

def a
  fail
  1
end

def a
  throw :b
  1
end

def a
  abort
  1
end

def a
  exit
  1
end

def a
  quit
  1
end
#---
# Conditions that always leave.
def a
  if b
    return
  else
    raise
  end
  1
end

def a
  if b
    return
  else
    2
  end
  1
end

def a
  if b
    2
  else
    return
  end
  1
end

def a
  if b
    return
  elsif c
    return
  else
    return
  end
  1
end

def a
  if b
    return
  elsif c
    return
  end
  1
end

def a
  b ? return : raise
  1
end

def a
  unless b
    return
  else
    return
  end
  1
end
#---
def a
  case b
  when 1 then return
  when 2 then raise
  else return
  end
  1
end

def a
  case b
  when 1 then return
  when 2
  else return
  end
  1
end

def a
  case b
  when 1 then return
  end
  1
end

def a
  case b
  when 1 then return
  else 2
  end
  1
end

def a
  case b
  in 1 then return
  in 2 then raise
  else return
  end
  1
end

def a
  case b
  in 1 then return
  end
  1
end

def a
  case b
  in 1 then 1
  else return
  end
  1
end
#---
# Inside something else.
def a
  b { return }
  while c do return end
  d && return
  e or return
  1
end

def a
  foo.instance_eval do
    raise
    1
  end
  foo.class_eval do
    raise
    1
  end
  foo.instance_eval do
    Kernel.raise
    1
  end
  foo.instance_eval do
    return
    1
  end
end
#---
# Methods of the file's own.
def a
  exit
  1
end

class B
  def exit; end
  def self.fail; end

  def a
    exit
    1
  end

  def b
    fail
    1
  end

  def c
    raise
    1
  end

  def d
    Kernel.exit
    1
  end
end
#--- {"why": "RuboCop takes what follows such a block for a part of it.", "source": "a.instance_eval do\n  raise\n  it\nend\ndef b\n  exit\n  1\nend\n"}
#--- {"source": "def a\n  exit\n  1\nend\na.instance_eval { raise; _1 }\ndef b\n  exit\n  1\nend\n"}
#--- {"source": "a.instance_eval { raise; c }\na { raise; it }\ndef b\n  exit\n  1\nend\n"}
