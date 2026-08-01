package main

/*
#include "memory.h"
*/
import "C"

import (
	"net/http"
	"unsafe"
)

// @Handler
func Handler(w http.ResponseWriter, r *http.Request) {
	ptr := C.AllocateSharedMemory(1024)
	_ = unsafe.Pointer(ptr)
	w.WriteHeader(http.StatusOK)
}

func main() {
	http.HandleFunc("/", Handler)
	_ = http.ListenAndServe(":8080", nil)
}
