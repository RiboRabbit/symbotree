# Case dispatch.
label() {
  case "$1" in
    200) echo ok ;;
    *) echo error ;;
  esac
}
