#---
while true
  a
end
while 1 do a end
until false
  a
end
until nil do a end
while false do a end
until true do a end
while nil do a end
while a do b end
while [] do b end
while true && a do b end
while true; end
#---
begin
  a
end while true
begin
  a
end until false
begin; a; end while b
a while true
a until false
a(1,
  2) while true
  (a
   b) while true
begin a end while true
x = (a while true)
#---
# A variable that begins in the loop and is read after it.
def a
  while true
    b = 1
    break
  end
  b
end

def a
  b = 0
  while true
    b = 1
    break
  end
  b
end

def a
  while true
    b = 1
    c(b)
  end
end

def a
  b = 0
  while true
    break
  end
  b
end

def a
  while true
    break
  end
  b = 1
  b
end

def a(b)
  while true
    b = 1
    break
  end
  b
end
#--- {"config": {"Enabled": true}}
if a
  foo(
    1
  ) until false
end
