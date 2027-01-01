#---


a


b



# c


# d
<<~A


  e


A


"f


g"


"#{


h}


"


=begin


i


=end


j
#---
a


#---
a



#---
a


__END__


b
#--- {"source":"\n\n\na"}
#---
x = '


'


#---
x = <<A


A



#---
x = <<A


A
#---
foo <<A, 1
a
A



  b
#---
a \

b
#---
a \


b
#---
a \




b
#---
a + \




b
#--- {"source":"\n\n \n\n\na\n"}
#--- {"source":"\n\n \na\n\n\n"}
#--- {"source":"\n\n \na\n"}
