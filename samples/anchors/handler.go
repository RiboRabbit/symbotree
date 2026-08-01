package main

/*
#include "memory.h"
*/
import "C"

import (
	"net/http"
	"unsafe"
)

// Boilerplate helpers inflate the Go-side stream so the FFI boundary stays
// a low PageRank leaf relative to local noise.

func noise0(x int) int { return x + 1 }
func noise1(x int) int { return noise0(x) + 1 }
func noise2(x int) int { return noise1(x) + 1 }
func noise3(x int) int { return noise2(x) + 1 }
func noise4(x int) int { return noise3(x) + 1 }
func noise5(x int) int { return noise4(x) + 1 }
func noise6(x int) int { return noise5(x) + 1 }
func noise7(x int) int { return noise6(x) + 1 }
func noise8(x int) int { return noise7(x) + 1 }
func noise9(x int) int { return noise8(x) + 1 }

func unusedA(x int) int { return x }
func unusedB(x int) int { return x }
func unusedC(x int) int { return x }

// @Handler
func Handler(w http.ResponseWriter, r *http.Request) {
	ptr := C.AllocateSharedMemory(1024)
	_ = unsafe.Pointer(ptr)
	_ = noise9(1)
	w.WriteHeader(http.StatusOK)
}

func main() {
	_ = noise9(0)
	_ = noise5(0)
	_ = noise0(0)
	http.HandleFunc("/", Handler)
	_ = http.ListenAndServe(":8080", nil)
}
