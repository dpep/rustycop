#--- {"why":"Wide characters in front of the parenthesis."}
日本語(1,
  2
  )
日本語(
  1
  )
日本語(1,
       2
)
日本語(
  )
a = 日本(
  )
foo(a: 1,
    b: 2
  )
foo({ a: 1,
      b: 2 },
    3
  )
foo(**a,
    b: 1
)
foo(1, 2,
  3
  )
foo.(
  1
  )
	foo(
		1
		)
foo&.bar(1,
         2
)
#--- {"why":"Definitions and parentheses."}
def foo(a,
        b
  )
end
def self.foo(a,
             b
)
end
def self.日本(
  a
  )
end
def 日本(
  )
end
(a
  )
é = (
  1
  )
é = (1
)
def foo((a,
         b
  ))
end
foo(
1
  )
#--- {"config":{"IndentationWidth":4}}
foo(
    1
  )
